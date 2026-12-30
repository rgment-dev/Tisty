use proptest::collection::vec;
use proptest::prelude::*;
use serde_json::{Value, json};
use tisty_talks::agents;
use tisty_talks::pieces::By;
use tisty_talks::talk::Errand;

use super::*;

/// One that says who it is and asks first.
static ASKING: [agents::Familiar; 1] = [agents::Familiar {
    named: "asking-acp",
    client: "asking",
    asks: agents::Asks {
        option: "mode",
        modes: &["default", "plan"],
    },
}];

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
    let mut talk = Talk::begin(&ASKING, errand);
    let who = "asking-acp";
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
    let word = if keys { Word::AsIs } else { Word::Covered };
    Part::since(talk, then).told(&Cover::new(ulid::Ulid::nil()), &|_| word)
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
    assert_eq!(
        whole.veiled, 3,
        "what a command does, an option and its value"
    );
    let said = |told: &[TalkPiece]| format!("{told:?}").matches("hunter2hunter2").count();
    assert_eq!(said(&whole.items), 9);
    assert_eq!(format!("{:?}", whole.options).matches("hunter2").count(), 0);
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
        let mut talk = Talk::begin(&ASKING, errand);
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

/// What the agent says in one go. It ends each by itself, and only what stops it cuts one anywhere.
#[derive(Debug, Clone)]
enum Block {
    Said(String),
    Thought(String),
    Tool(String),
}

const SECRETS: [&str; 2] = [
    concat!("ghp_", "q7Zk3Xw9Lm2Rt8Vb5Nc1Yd6Hf4Js0PaGeUiB"),
    concat!("ghp_", "T4uWn8KxE1sBz6QvM3jRc9LoYh7Dg2Fp5AaV"),
];
const FRAGMENT: usize = 8;
const WEIGHS: &str = "a line that weighs..\n";

fn blocks() -> impl Strategy<Value = Vec<Block>> {
    let line = prop_oneof![
        1 => (0..1000_u32).prop_map(|one| format!("an ordinary line {one}")),
        2 => (0..2_usize).prop_map(|one| format!("use {}", SECRETS[one])),
        1 => Just("ñandú — café 🦫".to_owned()),
    ];
    let text = (vec(line, 1..6), any::<bool>())
        .prop_map(|(lines, ends)| lines.join("\n") + if ends { "\n" } else { "" });
    let block = (0..3_u8, text).prop_map(|(which, text)| match which {
        0 => Block::Said(text),
        1 => Block::Thought(text),
        _ => Block::Tool(text),
    });
    // Now and then the first is so long that it goes on in another piece, wherever that falls.
    let bulk = prop_oneof![7 => Just(0_usize), 1 => 12_460..12_484_usize];
    (vec(block, 1..5), bulk).prop_map(|(mut blocks, bulk)| {
        if let Block::Said(text) | Block::Thought(text) = &mut blocks[0] {
            text.insert_str(0, &WEIGHS.repeat(bulk));
        }
        blocks
    })
}

struct Reader {
    then: u64,
    held: std::collections::BTreeMap<String, String>,
}

impl Reader {
    fn new() -> Self {
        Self {
            then: 0,
            held: std::collections::BTreeMap::new(),
        }
    }

    fn reads(&mut self, talk: &Talk) {
        for _ in 0..50 {
            let one = told(talk, self.then, false);
            let heard = all(&one).replace("a line that weighs..\\n", "");
            for secret in SECRETS {
                for at in 0..=secret.len() - FRAGMENT {
                    let part = &secret[at..at + FRAGMENT];
                    assert!(!heard.contains(part), "{part} got out");
                }
            }
            for item in one.items {
                let (id, text) = match item {
                    TalkPiece::Said { id, text } | TalkPiece::Thought { id, text } => (id, text),
                    TalkPiece::Tool { id, output, .. } => (id, output.unwrap_or_default()),
                    _ => continue,
                };
                self.held.insert(id, text);
            }
            match one.next {
                Some(next) if next != self.then => self.then = next,
                _ => return,
            }
        }
        panic!("it never comes to the end");
    }
}

struct Agent<'a> {
    talk: &'a mut Talk,
    number: usize,
}

impl Agent<'_> {
    fn says(&mut self, block: &Block, words: &str, so_far: &str) {
        let content = json!({ "type": "text", "text": words });
        let id = self.number.to_string();
        let said =
            |kind: &str| json!({ "sessionUpdate": kind, "messageId": id, "content": content });
        match block {
            Block::Said(_) => update(self.talk, said("agent_message_chunk")),
            Block::Thought(_) => update(self.talk, said("agent_thought_chunk")),
            Block::Tool(_) => {
                let mut told = tool("in_progress", "run", so_far);
                told["toolCallId"] = id.into();
                update(self.talk, told);
            }
        }
    }

    fn ends(&mut self, block: &Block, status: &str) {
        if let Block::Tool(_) = block {
            let id = self.number.to_string();
            let ended =
                json!({ "sessionUpdate": "tool_call_update", "toolCallId": id, "status": status });
            update(self.talk, ended);
        }
        self.number += 1;
    }
}

fn words_of(block: &Block) -> &str {
    match block {
        Block::Said(text) | Block::Thought(text) | Block::Tool(text) => text,
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    /// The agent is taken to be honest and the plugin is not: it may stop, close, go on again and read at any time.
    #[test]
    fn no_part_of_a_password_gets_out_and_no_other_line_is_missing(
        blocks in blocks(),
        sizes in vec(5..60_usize, 1..12),
        reads in vec(any::<bool>(), 1..9),
        stops in prop_oneof![1 => Just(None), 4 => (0..24_usize).prop_map(Some)],
        after in 0..4_usize,
        ending in 0..5_usize,
    ) {
        let mut talk = working();
        let mut reader = Reader::new();
        let mut spoken: Vec<Block> = Vec::new();
        let (mut nth, mut left_after) = (0_usize, None);
        let mut agent = Agent { talk: &mut talk, number: 10 };
        'all: for block in &blocks {
            let words = words_of(block);
            // What weighs comes at once, for it is where it ends that matters.
            let mut at = words.len().saturating_sub(400);
            while !words.is_char_boundary(at) { at -= 1; }
            let mut from = 0;
            loop {
                if at > from {
                    agent.says(block, &words[from..at], &words[..at]);
                }
                nth += 1;
                if reads[nth % reads.len()] {
                    reader.reads(agent.talk);
                }
                if stops == Some(nth) {
                    agent.talk.stop();
                    left_after = Some(after);
                }
                let over = at == words.len();
                let cut = left_after.is_some_and(|left| left == 0);
                if over || cut {
                    let so_far = words[..at].to_owned();
                    spoken.push(match block {
                        Block::Said(_) => Block::Said(so_far),
                        Block::Thought(_) => Block::Thought(so_far),
                        Block::Tool(_) => Block::Tool(so_far),
                    });
                    agent.ends(block, if cut { "failed" } else { "completed" });
                    reader.reads(agent.talk);
                    if cut {
                        break 'all;
                    }
                    break;
                }
                left_after = left_after.map(|left| left.saturating_sub(1));
                from = at;
                at = (at + sizes[nth % sizes.len()]).min(words.len());
                while !words.is_char_boundary(at) { at += 1; }
            }
        }
        let stopped = left_after.is_some();
        match (stopped, ending) {
            (true, 0) => turn_ends(&mut talk, "cancelled"),
            (true, 1) | (false, _) => turn_ends(&mut talk, "end_turn"),
            (true, 2) => talk.over(tisty_talks::talk::Why::Gone),
            (true, 3) => {
                hear(&mut talk, json!({ "id": 3, "error": { "code": 1, "message": "x" } }));
            }
            _ => {}
        }
        reader.reads(&talk);
        if !stopped {
            let held: Vec<&String> = reader.held.values().collect();
            let held = held.into_iter().map(String::as_str).collect::<Vec<_>>().join("\n");
            for line in spoken.iter().flat_map(|one| words_of(one).rsplit(WEIGHS).next().unwrap().lines()) {
                if !SECRETS.iter().any(|one| line.contains(one)) {
                    prop_assert!(held.contains(line), "{line} is missing");
                }
            }
        }

        let errand = Errand::Talk { folder: "room".into(), resume: Some("s".to_owned()), cut: talk.log().was_cut() };
        let mut again = Talk::begin(&ASKING, errand);
        let greeted = json!({ "protocolVersion": 1, "agentCapabilities": { "loadSession": true } });
        hear(&mut again, json!({ "id": 1, "result": greeted }));
        let mut reader = Reader::new();
        let mut agent = Agent { talk: &mut again, number: 10 };
        for block in &spoken {
            agent.says(block, words_of(block), words_of(block));
            reader.reads(agent.talk);
            agent.ends(block, "completed");
        }
        hear(&mut again, json!({ "id": 2, "result": {} }));
        reader.reads(&again);
    }
}

const FIRST: &str = "password=hunter2hunter2";
const SECOND: &str = "password=swordfish9swordfish";

fn told_by(talk: &Talk, said: &dyn Fn(At) -> Word) -> Told {
    Part::since(talk, 0).told(&Cover::new(ulid::Ulid::nil()), said)
}

fn says_apart(talk: &mut Talk, id: &str, words: &str) {
    let content = json!({ "type": "text", "text": words });
    update(
        talk,
        json!({ "sessionUpdate": "agent_message_chunk", "messageId": id, "content": content }),
    );
}

fn two_pieces() -> Talk {
    let mut talk = working();
    says_apart(&mut talk, "a", &format!("{FIRST}\n"));
    says_apart(&mut talk, "b", &format!("{SECOND}\n"));
    turn_ends(&mut talk, "end_turn");
    talk
}

#[test]
fn as_it_is_passes_only_the_piece_it_was_said_of() {
    let talk = two_pieces();
    let covered = told_by(&talk, &|_| Word::Covered);
    assert_eq!(covered.holding.len(), 2);
    assert!(!all(&covered).contains("hunter2") && !all(&covered).contains("swordfish"));

    let first = covered.holding[0].at;
    let one = told_by(&talk, &|at| {
        if at == first {
            Word::AsIs
        } else {
            Word::Covered
        }
    });
    assert!(all(&one).contains(FIRST) && !all(&one).contains("swordfish"));
    assert_eq!(one.veiled, 1);
}

#[test]
fn a_piece_that_changed_since_it_was_passed_is_covered_again() {
    let mut talk = working();
    update(&mut talk, tool("completed", "run", FIRST));
    let before = told_by(&talk, &|_| Word::Covered).holding[0].at;
    let passed = |at: At| {
        if at == before {
            Word::AsIs
        } else {
            Word::Covered
        }
    };
    assert!(all(&told_by(&talk, &passed)).contains(FIRST));

    update(&mut talk, tool("completed", "run", SECOND));
    let after = told_by(&talk, &passed);
    assert!(!all(&after).contains("swordfish") && !all(&after).contains("hunter2"));
    assert_ne!(after.holding[0].at, before);
}

#[test]
fn one_left_out_says_nothing_of_the_piece() {
    let talk = two_pieces();
    let first = told_by(&talk, &|_| Word::Covered).holding[0].at;
    let one = told_by(&talk, &|at| {
        if at == first {
            Word::LeftOut
        } else {
            Word::Covered
        }
    });
    let texts: Vec<&str> = one
        .items
        .iter()
        .filter_map(|one| match one {
            TalkPiece::Said { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(texts[0], HALF_A_LINE);
    assert!(texts[1].starts_with("password="));
}

#[test]
fn what_still_arrives_is_covered_and_asked_of_nobody() {
    let mut open = working();
    says(&mut open, &format!("{FIRST}\n"));
    let mut runs = working();
    update(&mut runs, tool("in_progress", "run", &format!("{FIRST}\n")));
    for talk in [open, runs] {
        let told = told_by(&talk, &|_| Word::AsIs);
        assert!(told.holding.is_empty());
        assert!(!all(&told).contains("hunter2"));
        assert!(told.veiled > 0);
    }
}

#[test]
fn the_names_of_commands_and_options_are_never_passed() {
    let mut talk = working();
    let commands = json!([{ "name": "run", "description": FIRST }, { "name": SECOND }]);
    let commands =
        json!({ "sessionUpdate": "available_commands_update", "availableCommands": commands });
    update(&mut talk, commands);
    let options = json!([
        { "id": "model", "currentValue": "a", "options": [{ "value": "a" }, { "value": SECOND }] },
        { "id": SECOND, "currentValue": "a", "options": [{ "value": "a" }] },
        { "id": "other", "currentValue": SECOND, "options": [{ "value": SECOND }] },
    ]);
    update(
        &mut talk,
        json!({ "sessionUpdate": "config_option_update", "configOptions": options }),
    );
    turn_ends(&mut talk, "end_turn");

    let told = told_by(&talk, &|_| Word::AsIs);
    let offered: Vec<&str> = told.options.iter().map(|one| &*one.option).collect();
    assert_eq!(offered, ["model"]);
    assert!(!all(&told).contains("swordfish") && !all(&told).contains("hunter2"));
    assert!(told.holding.is_empty());
}

const SAID_BARE: &str = "zorro-lila-42";

fn heard_of(tool: Value) -> String {
    let mut talk = working();
    update(&mut talk, tool);
    turn_ends(&mut talk, "end_turn");
    all(&told(&talk, 0, false))
}

#[test]
fn a_command_that_writes_a_file_of_variables_is_covered_as_the_file() {
    for title in [
        format!("cat > .env <<EOF\nSTRIPE={SAID_BARE}\nEOF"),
        format!("echo STRIPE={SAID_BARE} >> .env"),
        format!("sed -i s/old/{SAID_BARE}/ prod.env"),
        format!("printf {SAID_BARE}|tee .env"),
        format!("{SAID_BARE} .env"),
    ] {
        let said = heard_of(tool("completed", &title, "ok\n"));
        assert!(!said.contains(SAID_BARE), "{said}");
    }
    for title in ["cat .env", "Read prod.env", "Read C:/work/prod.env"] {
        assert!(
            heard_of(tool("completed", title, "")).contains(title),
            "{title}"
        );
    }
}

#[test]
fn a_file_of_variables_is_known_by_what_the_tool_was_called_with() {
    let output = format!("STRIPE={SAID_BARE}\n");
    for asked in [
        json!({ "command": "cat .env" }),
        json!({ "command": ["sh", "-c", "cat prod.env|sort"] }),
        json!({ "of": { "file_path": "C:\\work\\prod.env" } }),
    ] {
        let mut runs = tool("completed", "Show the settings", &output);
        runs["rawInput"] = asked.clone();
        let said = heard_of(runs);
        assert!(!said.contains(SAID_BARE), "{asked} {said}");
        assert!(!said.contains("cat prod.env"), "{said}");
    }
    let mut long = tool("completed", "Show the settings", &output);
    let text = "word ".repeat(40_000);
    long["rawInput"] = json!({ "command": format!("cat > notes <<EOF\n{text}\nEOF\ncat .env") });
    assert!(!heard_of(long).contains(SAID_BARE));

    let mut code = tool("completed", "Edit src/config.ts", "2 lines changed\n");
    code["rawInput"] = json!({ "new": "const all = { ...process.env, ...import.meta.env };" });
    assert!(heard_of(code).contains("2 lines changed"));

    let mut plain = tool("completed", "Show the settings", "COLOUR=blue\n");
    plain["rawInput"] = json!({ "command": "cat settings.ini" });
    assert!(heard_of(plain).contains("COLOUR=blue"));
}

#[test]
fn a_file_of_variables_is_known_whatever_goes_on_after_its_name() {
    let titles = [
        "cat .env",
        "cat prod.env|sort",
        "cat prod.env;ls",
        "cat prod.env>all",
        "cat --file=prod.env",
        "Read prod.env:1-20",
        "Read prod.env#L3",
        "Read [prod.env](file:///a/prod.env)",
        "Read **prod.env**",
        "Read <prod.env>",
        "Read prod.env.",
        "Read {prod.env}",
    ];
    let shown = titles.into_iter().filter(|title| {
        let said = heard_of(tool("completed", title, &format!("STRIPE={SAID_BARE}\n")));
        said.contains(SAID_BARE)
    });
    assert_eq!(shown.collect::<Vec<_>>(), Vec::<&str>::new());
}

#[test]
fn a_key_that_opens_in_the_half_of_a_line_is_covered_in_the_piece_after() {
    let line = "MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQC7VJTUt9Us8cKj";
    let (opens, shuts) = (
        ["-----BEGIN", "PRIVATE KEY-----"],
        ["-----END", "PRIVATE KEY-----"],
    );
    for long in [262_140, 262_100, 200_000] {
        let mut talk = working();
        says(&mut talk, &"x".repeat(long));
        let rows = format!("{line}\n").repeat(6);
        says(&mut talk, &format!(" {}\n{rows}", opens.join(" ")));
        says(&mut talk, &format!("{}\nafter\n", shuts.join(" ")));
        turn_ends(&mut talk, "end_turn");
        let said = all(&told(&talk, 0, false));
        assert!(!said.contains(line), "{long}");
        assert!(said.contains("after"), "{long}");
    }
}

#[test]
fn a_key_that_opens_two_pieces_before_is_still_covered() {
    let line = "MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQC7VJTUt9Us8cKj";
    let opens = ["-----BEGIN", "PRIVATE KEY-----"].join(" ");
    let mut talk = working();
    says(&mut talk, &format!("{}\n{opens}\n", "x".repeat(262_100)));
    says(&mut talk, &format!("{line}\n"));
    says(&mut talk, &format!("{line}\n").repeat(262_144 / 65));
    turn_ends(&mut talk, "end_turn");
    let said = all(&told(&talk, 0, false));
    assert!(!said.contains(line));
}

#[test]
fn a_file_of_variables_is_still_one_whatever_is_said_after() {
    let output = format!("STRIPE={SAID_BARE}\n");
    let titled = tool("in_progress", "cat .env", &output);
    let mut called = tool("in_progress", "Show the settings", &output);
    called["rawInput"] = json!({ "command": "cat .env" });
    let mut placed = tool("in_progress", "Show the settings", &output);
    placed["locations"] = json!([{ "path": "/a/.env" }]);
    let told_after = |first: &Value, after: &Value| {
        let mut talk = working();
        update(&mut talk, first.clone());
        let mut one = json!({ "sessionUpdate": "tool_call_update", "toolCallId": "1" });
        one["status"] = json!("completed");
        let more = after.as_object().unwrap().clone();
        one.as_object_mut().unwrap().extend(more);
        update(&mut talk, one);
        turn_ends(&mut talk, "end_turn");
        all(&told(&talk, 0, false))
    };
    for (first, after) in [
        (&titled, json!({ "title": "Shown" })),
        (&called, json!({ "rawInput": {} })),
        (&called, json!({ "rawInput": { "description": "Show" } })),
        (&placed, json!({ "locations": [] })),
        (&titled, tool("completed", "Shown", &output)),
    ] {
        let said = told_after(first, &after);
        assert!(!said.contains(SAID_BARE), "{after} {said}");
    }
}

#[test]
fn a_file_named_as_the_variables_of_a_program_is_a_file() {
    let output = format!("STRIPE={SAID_BARE}\n");
    for title in [
        "cat prod-process.env",
        "cat ./process.env",
        "Read /a/my_process.env",
        "cat process.env",
    ] {
        let said = heard_of(tool("completed", title, &output));
        assert!(!said.contains(SAID_BARE), "{title}");
    }
    for asked in [
        json!({ "command": "cat ./process.env" }),
        json!({ "command": "cat my_process.env" }),
        json!({ "file_path": "process.env" }),
    ] {
        let mut runs = tool("completed", "Show the settings", &output);
        runs["rawInput"] = asked.clone();
        assert!(!heard_of(runs).contains(SAID_BARE), "{asked}");
    }
}

#[test]
fn a_call_with_more_names_than_are_kept_is_covered_whole() {
    let mut runs = tool(
        "completed",
        "Show the settings",
        &format!("STRIPE={SAID_BARE}\n"),
    );
    let many = (0..300)
        .map(|nth| format!("a.env{nth}x "))
        .collect::<String>();
    runs["rawInput"] = json!({ "command": format!("ls {many}; cat .env") });
    let mut talk = working();
    update(&mut talk, runs);
    turn_ends(&mut talk, "end_turn");
    let told = told_by(&talk, &|_| Word::AsIs);
    assert!(!all(&told).contains(SAID_BARE));
    assert!(told.holding.is_empty());
}
