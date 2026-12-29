use serde_json::{Value, json};
use tisty_talks::agents;
use tisty_talks::pieces::By;
use tisty_talks::talk::Errand;

use super::*;

fn hear(talk: &mut Talk, mut said: Value) {
    said["jsonrpc"] = "2.0".into();
    let line = format!("{said}\n");
    talk.hear_line(line.as_bytes());
}

fn update(talk: &mut Talk, said: Value) {
    let params = json!({ "sessionId": "s", "update": said });
    hear(
        talk,
        json!({ "method": "session/update", "params": params }),
    );
}

fn says(talk: &mut Talk, words: &str) {
    let content = json!({ "type": "text", "text": words });
    update(
        talk,
        json!({ "sessionUpdate": "agent_message_chunk", "content": content }),
    );
}

fn working() -> Talk {
    let errand = Errand::Talk {
        folder: "room".into(),
        resume: None,
        cut: false,
    };
    let mut talk = Talk::begin(agents::way("claude-code").unwrap(), errand);
    let who = "@agentclientprotocol/claude-agent-acp";
    hear(
        &mut talk,
        json!({ "id": 1, "result": { "protocolVersion": 1, "agentInfo": { "name": who } } }),
    );
    let options = json!([
        { "id": "mode", "currentValue": "default", "options": [{ "value": "default" }] },
        { "id": "model", "currentValue": "a", "options": [{ "value": "a" }] },
    ]);
    hear(
        &mut talk,
        json!({ "id": 2, "result": { "sessionId": "s", "configOptions": options } }),
    );
    talk.say(By::Plugin, "go", &[]).unwrap();
    talk
}

fn told(talk: &Talk, then: u64, keys: bool) -> Told {
    Part::since(talk, then).told(&Cover::new(keys, ulid::Ulid::nil()))
}

fn all(told: &Told) -> String {
    let items = serde_json::to_string(&told.items).unwrap();
    items + &serde_json::to_string(&told.options).unwrap()
}

fn turn_ends(talk: &mut Talk, why: &str) {
    hear(talk, json!({ "id": 3, "result": { "stopReason": why } }));
}

fn tool(status: &str, title: &str, output: &str) -> Value {
    let content = json!({ "type": "text", "text": output });
    json!({ "sessionUpdate": "tool_call", "toolCallId": "1", "title": title, "status": status,
        "content": [{ "type": "content", "content": content }] })
}

#[test]
fn a_line_is_told_once_it_is_whole_and_then_nothing_is_missed() {
    let mut talk = working();
    says(&mut talk, "the key is ab");
    let early = told(&talk, 0, false);
    assert!(matches!(
        &early.items[..],
        [TalkPiece::Sent { mine: true, .. }]
    ));

    says(&mut talk, "c\nand");
    let one = told(&talk, early.next.unwrap(), false);
    assert!(matches!(&one.items[..], [TalkPiece::Said { text, .. }] if text == "the key is abc\n"));

    turn_ends(&mut talk, "end_turn");
    let late = told(&talk, one.next.unwrap(), false);
    assert!(
        matches!(&late.items[..], [TalkPiece::Said { text, .. }] if text == "the key is abc\nand")
    );
    assert!(told(&talk, late.next.unwrap(), false).items.is_empty());
}

#[test]
fn half_a_password_is_never_told_however_the_words_end() {
    let half = "one\nit ends in hunter2hun";
    type Ends = fn(&mut Talk);
    let ends: [Ends; 5] = [
        |talk| {
            talk.stop();
            turn_ends(talk, "end_turn");
        },
        |talk| turn_ends(talk, "cancelled"),
        |talk| turn_ends(talk, "max_tokens"),
        |talk| {
            hear(
                talk,
                json!({ "id": 3, "error": { "code": 1, "message": "x" } }),
            )
        },
        |talk| talk.over(tisty_talks::talk::Why::Done),
    ];
    for end in ends {
        let mut talk = working();
        says(&mut talk, half);
        update(&mut talk, tool("in_progress", "run", half));
        says(&mut talk, half);
        let before = told(&talk, 0, false);
        end(&mut talk);
        let after = told(&talk, 0, false);

        // What came before the tool was said to its end.
        assert_eq!(all(&before).matches("hunter2hun").count(), 1);
        assert_eq!(all(&after).matches("hunter2hun").count(), 1);
        assert_eq!(all(&after).matches(HALF_A_LINE).count(), 2);
    }
}

#[test]
fn half_a_password_is_not_told_by_what_comes_after_it_was_told_to_stop() {
    let half = "one\nit ends in hunter2hun";
    let afters: [fn(&mut Talk); 4] = [
        |talk| {
            let content = json!({ "type": "text", "text": "hm" });
            let said = json!({ "sessionUpdate": "agent_thought_chunk", "content": content });
            update(talk, said);
        },
        |talk| update(talk, tool("completed", "run", "ok\n")),
        |talk| {
            let ends = json!({ "sessionUpdate": "tool_call_update", "toolCallId": "2", "status": "failed" });
            update(talk, ends);
        },
        |_| {},
    ];
    for after in afters {
        let mut talk = working();
        let mut runs = tool("in_progress", "run", half);
        runs["toolCallId"] = "2".into();
        update(&mut talk, runs);
        says(&mut talk, half);
        talk.stop();
        after(&mut talk);
        assert!(!all(&told(&talk, 0, false)).contains("hunter2hun"));
        turn_ends(&mut talk, "cancelled");
        let late = json!({ "sessionUpdate": "tool_call_update", "toolCallId": "2", "status": "completed" });
        update(&mut talk, late);
        assert!(!all(&told(&talk, 0, false)).contains("hunter2hun"));
        assert!(talk.log().was_cut());
    }
}

#[test]
fn a_key_of_many_lines_is_covered_in_the_piece_it_goes_on_in() {
    let mut talk = working();
    let line = "MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQC7VJTUt9Us8cKj";
    let before = "an ordinary line of words\n".repeat(262_100 / 26);
    let key = format!(
        "-----BEGIN PRIVATE KEY-----\n{}",
        format!("{line}\n").repeat(26)
    );
    says(&mut talk, &format!("{before}{key}"));
    says(&mut talk, "-----END PRIVATE KEY-----\nafter\n");
    turn_ends(&mut talk, "end_turn");

    let part = told(&talk, 0, false);
    assert!(part.items.len() > 2, "it takes more than one piece");
    assert!(!all(&part).contains(line) && all(&part).contains("after"));
}

#[test]
fn what_is_said_at_rest_is_told_whole_once_it_is_quiet() {
    let mut talk = working();
    turn_ends(&mut talk, "end_turn");
    says(&mut talk, "one more thing");
    let early = told(&talk, 0, false);
    assert!(!all(&early).contains("one more thing"));

    assert!(talk.is_midway_at_rest());
    talk.settle();

    assert!(all(&told(&talk, early.next.unwrap(), false)).contains("one more thing"));
}

#[test]
fn a_line_too_long_for_one_piece_is_told_in_neither_half() {
    let mut talk = working();
    says(&mut talk, &format!("{}hunter2", "x".repeat(262_140)));
    says(&mut talk, "hunter2\nafter\n");
    turn_ends(&mut talk, "end_turn");

    let said = all(&told(&talk, 0, false));
    assert!(!said.contains("hunter") && !said.contains("hunt") && said.contains("after"));
}

#[test]
fn a_password_is_covered_wherever_the_agent_says_it() {
    let line = "password=hunter2hunter2";
    let mut talk = working();
    says(&mut talk, &format!("{line}\n"));
    let content = json!([{ "type": "diff", "path": line, "oldText": line, "newText": line },
        { "type": "content", "content": { "type": "text", "text": line } }]);
    let call = json!({ "sessionUpdate": "tool_call", "toolCallId": "1", "title": line, "status": "completed",
        "locations": [{ "path": line }], "content": content });
    update(&mut talk, call);
    let plan = json!({ "sessionUpdate": "plan", "entries": [{ "content": line }] });
    update(&mut talk, plan);
    let notice = json!({ "sessionUpdate": "notice", "title": line });
    update(&mut talk, notice);
    let commands = json!([{ "name": "run", "description": line }, { "name": line }]);
    let commands =
        json!({ "sessionUpdate": "available_commands_update", "availableCommands": commands });
    update(&mut talk, commands);
    let value = |value: &str| json!([{ "value": value }, { "value": "b", "name": line }]);
    let options = json!([
        { "id": "mode", "currentValue": "default", "options": [{ "value": "default" }] },
        { "id": "model", "name": line, "currentValue": "b", "options": value(line) },
        { "id": line, "currentValue": "b", "options": value("a") },
        { "id": "other", "currentValue": line, "options": value(line) },
    ]);
    let options = json!({ "sessionUpdate": "config_option_update", "configOptions": options });
    update(&mut talk, options);

    let covered = told(&talk, 0, false);
    assert!(!all(&covered).contains("hunter2"));
    let offered: Vec<&str> = covered.options.iter().map(|one| &*one.option).collect();
    assert_eq!(offered, ["model"]);
    let whole = told(&talk, 0, true);
    assert_eq!(whole.veiled, 0);
    assert!(all(&whole).matches("hunter2hunter2").count() >= 15);
}

#[test]
fn every_value_of_a_file_of_variables_is_covered() {
    for title in ["cat .env", "Read `/home/me/.env.local`"] {
        let mut talk = working();
        update(
            &mut talk,
            tool("completed", title, "COLOR=teal\nCITY=oslo\n"),
        );
        let said = all(&told(&talk, 0, false));
        assert!(!said.contains("teal") && !said.contains("oslo"), "{said}");
        assert!(said.contains("COLOR"));
    }
}

#[test]
fn every_value_is_covered_when_only_where_it_was_read_from_says_so() {
    let mut talk = working();
    let from = json!({ "uri": "file:///p/.env", "text": "FOO=zebra77" });
    let content =
        json!([{ "type": "content", "content": { "type": "resource", "resource": from } }]);
    let call = json!({ "sessionUpdate": "tool_call", "toolCallId": "1", "title": "Read",
        "status": "completed", "content": content });
    update(&mut talk, call);
    assert!(!all(&told(&talk, 0, false)).contains("zebra77"));
}

#[test]
fn a_private_key_is_covered_from_its_first_line_as_it_comes() {
    let mut talk = working();
    says(
        &mut talk,
        "-----BEGIN PRIVATE KEY-----\nMIIEvQIBADANBgkqhkiG9w0BAQEFAASC\n",
    );
    assert!(!all(&told(&talk, 0, false)).contains("MIIEvQIBADANBgkq"));
}

#[test]
fn what_a_tool_still_writes_is_told_by_whole_lines_until_it_ends() {
    let mut talk = working();
    update(&mut talk, tool("in_progress", "run", "one\ntwo is ab"));
    let output = |told: &Told| match told.items.last() {
        Some(TalkPiece::Tool { output, .. }) => output.clone().unwrap(),
        other => panic!("{other:?}"),
    };

    let half = told(&talk, 0, false);
    assert_eq!(output(&half), "one\n");
    update(&mut talk, tool("completed", "run", "one\ntwo is abcd"));
    let whole = told(&talk, half.next.unwrap(), false);
    assert_eq!(output(&whole), "one\ntwo is abcd");
}

#[test]
fn a_reader_is_never_held_back_by_what_is_still_going_on() {
    let mut talk = working();
    update(&mut talk, tool("in_progress", "run", "one"));
    for at in 0..30 {
        let content = json!({ "type": "text", "text": format!("{at} {}\n", "x".repeat(60_000)) });
        let said = json!({ "sessionUpdate": "agent_message_chunk", "messageId": at.to_string(), "content": content });
        update(&mut talk, said);
    }

    let (mut then, mut said) = (0, std::collections::BTreeSet::new());
    for _ in 0..12 {
        let one = told(&talk, then, false);
        then = one.next.unwrap();
        said.extend(one.items.into_iter().filter_map(|one| match one {
            TalkPiece::Said { id, .. } => Some(id),
            _ => None,
        }));
    }
    assert_eq!(said.len(), 30);
}

#[test]
fn one_gone_on_with_that_was_cut_tells_no_line_that_may_be_half() {
    for (cut, ends) in [(false, false), (true, false), (true, true)] {
        let errand = Errand::Talk {
            folder: "room".into(),
            resume: Some("s".to_owned()),
            cut,
        };
        let mut talk = Talk::begin(agents::way("claude-code").unwrap(), errand);
        let can = json!({ "loadSession": true });
        hear(
            &mut talk,
            json!({ "id": 1, "result": { "protocolVersion": 1, "agentCapabilities": can } }),
        );
        says(&mut talk, "one\nit ends in hunter2hun");
        assert!(told(&talk, 0, false).items.is_empty(), "too soon to tell");
        if ends {
            talk.over(tisty_talks::talk::Why::Done);
        } else {
            hear(&mut talk, json!({ "id": 2, "result": {} }));
        }
        assert_eq!(talk.log().was_cut(), cut || ends);

        let said = all(&told(&talk, 0, false));
        assert_eq!(said.contains("hunter2hun"), !cut, "{said}");
        assert!(said.contains("one"));
    }
}

#[test]
fn what_says_if_it_asks_is_told_and_never_offered_to_change() {
    let talk = working();
    let told = told(&talk, 0, false);

    assert!(told.asks);
    let offered: Vec<&str> = told.options.iter().map(|one| &*one.option).collect();
    assert_eq!(offered, ["model"]);
}

#[test]
fn a_long_one_comes_in_parts_and_ends_when_it_is_over() {
    let mut talk = working();
    for at in 0..20 {
        let content = json!({ "type": "text", "text": format!("{at} {}\n", "x".repeat(60_000)) });
        let said = json!({ "sessionUpdate": "agent_message_chunk", "messageId": at.to_string(), "content": content });
        update(&mut talk, said);
    }
    talk.over(tisty_talks::talk::Why::Done);

    let (mut then, mut said, mut parts) = (0, 0, 0);
    loop {
        let one = told(&talk, then, true);
        let its = one.items.iter();
        said += its
            .filter(|one| matches!(one, TalkPiece::Said { .. }))
            .count();
        parts += 1;
        match one.next {
            Some(next) => then = next,
            None => break,
        }
    }
    assert_eq!(said, 20);
    assert!(parts > 3);
}
