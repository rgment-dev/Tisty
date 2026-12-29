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
    Part::since(talk, then).told(&Cover::new(keys))
}

fn next(told: &Told) -> u64 {
    told.next.as_ref().unwrap().parse().unwrap()
}

#[test]
fn a_line_is_told_once_it_is_whole_and_then_nothing_is_missed() {
    let mut talk = working();
    says(&mut talk, "first line\nthe key is abc");

    let one = told(&talk, 0, false);
    assert_eq!(one.items.len(), 2);
    assert_eq!(told(&talk, next(&one), false).items.len(), 1);

    let mut none = working();
    says(&mut none, "the key is abc");
    let early = told(&none, 0, false);
    assert!(matches!(
        &early.items[..],
        [TalkPiece::Sent { mine: true, .. }]
    ));
    hear(
        &mut none,
        json!({ "id": 3, "result": { "stopReason": "end_turn" } }),
    );
    let late = told(&none, next(&early), false);
    assert!(matches!(&late.items[..], [TalkPiece::Said { .. }]));
    assert!(told(&none, next(&late), false).items.is_empty());
}

#[test]
fn nothing_of_what_was_said_is_told_uncovered_but_to_whom_may_have_it() {
    let secret = "hunter2hunter2";
    let mut talk = working();
    says(&mut talk, &format!("{secret}\n"));
    let content = json!([{ "type": "diff", "path": secret, "oldText": secret, "newText": secret },
        { "type": "content", "content": { "type": "text", "text": secret } }]);
    update(
        &mut talk,
        json!({ "sessionUpdate": "tool_call", "toolCallId": "1", "title": secret,
        "locations": [{ "path": secret }], "content": content }),
    );
    update(
        &mut talk,
        json!({ "sessionUpdate": "plan", "entries": [{ "content": secret }] }),
    );
    update(
        &mut talk,
        json!({ "sessionUpdate": "notice", "title": secret }),
    );
    let commands = json!([{ "name": "run", "description": secret }]);
    update(
        &mut talk,
        json!({ "sessionUpdate": "available_commands_update", "availableCommands": commands }),
    );

    let covered = told(&talk, 0, false);
    assert!(
        !serde_json::to_string(&covered.items)
            .unwrap()
            .contains(secret)
    );
    assert_eq!(covered.veiled, 11);
    let whole = told(&talk, 0, true);
    assert_eq!(whole.veiled, 0);
    assert_eq!(
        serde_json::to_string(&whole.items)
            .unwrap()
            .matches(secret)
            .count(),
        10
    );
}

#[test]
fn what_a_tool_still_writes_is_told_by_whole_lines_until_it_ends() {
    let mut talk = working();
    let wrote =
        |text: &str| json!([{ "type": "content", "content": { "type": "text", "text": text } }]);
    let begun = json!({ "sessionUpdate": "tool_call", "toolCallId": "1", "title": "run",
        "status": "in_progress", "content": wrote("one\nthe key is ab") });
    update(&mut talk, begun);
    let output = |told: &Told| match told.items.last() {
        Some(TalkPiece::Tool { output, .. }) => output.clone().unwrap(),
        other => panic!("{other:?}"),
    };

    let part = Part::since(&talk, 0);
    let half = part.told(&Cover::telling(|text| text.replace("abcd", "*")));
    assert_eq!(output(&half), "one\n");
    let ended = json!({ "sessionUpdate": "tool_call_update", "toolCallId": "1",
        "status": "completed", "content": wrote("one\nthe key is abcd") });
    update(&mut talk, ended);
    let part = Part::since(&talk, next(&half));
    let whole = part.told(&Cover::telling(|text| text.replace("abcd", "*")));
    assert_eq!(output(&whole), "one\nthe key is *");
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
        said += one
            .items
            .iter()
            .filter(|one| matches!(one, TalkPiece::Said { .. }))
            .count();
        parts += 1;
        match one.next {
            Some(next) => then = next.parse().unwrap(),
            None => break,
        }
    }
    assert_eq!(said, 20);
    assert!(parts > 3);
}

#[test]
fn no_call_is_let_in_while_a_password_cannot_be_told_from_a_word() {
    use super::super::covering::TELLS_THEM_APART;
    let ready = tisty_plugin::family::doors()
        .filter(|one| one.name.starts_with("talks."))
        .any(|one| one.ready);
    assert!(TELLS_THEM_APART || !ready);
}
