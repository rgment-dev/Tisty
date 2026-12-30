use serde_json::{Value, json};

use super::*;
use crate::agents;
use crate::pieces::Tool;
use crate::pieces::{Step, TEXT_AT_MOST};

const NAME: &str = "asking-acp";

/// One that says who it is and asks first.
static ASKING: [agents::Familiar; 1] = [agents::Familiar {
    named: "asking-acp",
    client: "asking",
    asks: agents::Asks {
        option: "mode",
        modes: &["default", "plan"],
    },
}];
const SESSION: &str = "session-1";

#[derive(Clone, Copy)]
enum Set {
    Takes,
    KeepsItsOwn,
    Fails,
    SaysNothing,
    Waits,
}

#[derive(Clone)]
struct Agent {
    name: &'static str,
    version: u64,
    can: Value,
    set: Set,
    who: &'static str,
}

impl Default for Agent {
    fn default() -> Self {
        Self {
            name: NAME,
            version: 1,
            can: json!({ "loadSession": true }),
            set: Set::Takes,
            who: "authenticated",
        }
    }
}

fn options(mode: &str) -> Value {
    json!([
        { "id": "mode", "currentValue": mode, "options": [{ "value": "auto" }, { "value": "default" }] },
        { "id": "fast", "currentValue": false },
    ])
}

impl Agent {
    fn answer(&self, line: &Value) -> Option<Value> {
        let id = line.get("id")?;
        let result = match line["method"].as_str()? {
            "initialize" => json!({
                "protocolVersion": self.version,
                "agentInfo": { "name": self.name },
                "agentCapabilities": self.can,
            }),
            "auth/status" => json!({ "state": self.who }),
            "session/new" => json!({ "sessionId": SESSION, "configOptions": options("auto") }),
            "session/load" | "session/resume" => json!({ "configOptions": options("auto") }),
            "session/set_config_option" => match self.set {
                Set::Takes => json!({ "configOptions": options("default") }),
                Set::KeepsItsOwn => json!({ "configOptions": options("auto") }),
                Set::SaysNothing => json!({}),
                Set::Fails => {
                    return Some(json!({ "id": id, "error": { "code": -32603 } }));
                }
                Set::Waits => return None,
            },
            _ => return None,
        };
        Some(json!({ "id": id, "result": result }))
    }
}

fn sent(talk: &mut Talk) -> Vec<Value> {
    let lines = talk.to_send();
    let parsed = lines.iter().map(|one| serde_json::from_str(one).unwrap());
    parsed.collect()
}

fn hear(talk: &mut Talk, mut said: Value) {
    said["jsonrpc"] = "2.0".into();
    line(talk, said.to_string().as_bytes());
}

fn line(talk: &mut Talk, said: &[u8]) {
    if let Some(heard) = wire::read(said).unwrap() {
        talk.hear(heard);
    }
}

fn drive(talk: &mut Talk, agent: &Agent) -> Vec<Value> {
    let mut all = Vec::new();
    loop {
        let lines = sent(talk);
        if lines.is_empty() {
            return all;
        }
        for line in lines {
            if let Some(answer) = agent.answer(&line) {
                hear(talk, answer);
            }
            all.push(line);
        }
    }
}

fn begin(resume: Option<&str>) -> Talk {
    let errand = Errand::Talk {
        folder: "room".into(),
        resume: resume.map(str::to_owned),
        cut: false,
    };
    Talk::begin(&ASKING, errand)
}

fn opened_with(agent: Agent) -> Talk {
    let mut talk = begin(None);
    drive(&mut talk, &agent);
    talk
}

fn opened() -> Talk {
    let talk = opened_with(Agent::default());
    assert_eq!(talk.state(), State::Resting);
    assert!(talk.asks_first());
    talk
}

fn methods(lines: &[Value]) -> Vec<&str> {
    lines
        .iter()
        .filter_map(|one| one["method"].as_str())
        .collect()
}

fn update(talk: &mut Talk, said: Value) {
    let params = json!({ "sessionId": SESSION, "update": said });
    hear(
        talk,
        json!({ "method": "session/update", "params": params }),
    );
}

fn chunk(talk: &mut Talk, kind: &str, words: &str) {
    let content = json!({ "type": "text", "text": words });
    update(talk, json!({ "sessionUpdate": kind, "content": content }));
}

fn options_offered() -> Value {
    json!([
        { "kind": "allow_always", "optionId": "always" },
        { "kind": "allow_once", "optionId": "once" },
        { "kind": "reject_once", "optionId": "no" },
    ])
}

fn permission(talk: &mut Talk, id: &str, session: &str, call: Value, offered: Value) {
    let params = json!({ "sessionId": session, "toolCall": call, "options": offered });
    hear(
        talk,
        json!({ "id": id, "method": "session/request_permission", "params": params }),
    );
}

fn asks_leave(talk: &mut Talk, id: &str) {
    let call = json!({ "toolCallId": id, "title": "Run", "rawInput": { "command": "ls" } });
    permission(talk, id, SESSION, call, options_offered());
}

fn first_ask(talk: &Talk) -> u64 {
    talk.waiting().next().unwrap().id
}

fn cancelled(line: &Value) -> bool {
    line["result"]["outcome"] == json!({ "outcome": "cancelled" })
}

fn ended(talk: &mut Talk, prompt: &Value, reason: &str) {
    let result = json!({ "stopReason": reason });
    hear(talk, json!({ "id": prompt["id"], "result": result }));
}

fn turn(talk: &mut Talk, by: By) -> Value {
    talk.say(by, "go", &[]).unwrap();
    let lines = sent(talk);
    assert_eq!(methods(&lines), ["session/prompt"]);
    lines[0].clone()
}

fn notices(talk: &Talk) -> Vec<Notice> {
    let pieces = talk.log().pieces();
    pieces
        .filter_map(|one| match &one.kind {
            Kind::Notice(notice) => Some(notice.clone()),
            _ => None,
        })
        .collect()
}

fn said(talk: &Talk) -> Vec<String> {
    let pieces = talk.log().pieces();
    pieces
        .filter_map(|one| match &one.kind {
            Kind::Said(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn tools(talk: &Talk) -> Vec<Tool> {
    let pieces = talk.log().pieces();
    pieces
        .filter_map(|one| match &one.kind {
            Kind::Did(tool) => Some(tool.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_agent_is_offered_no_files_terminal_or_signing_in() {
    let mut talk = begin(None);
    let lines = sent(&mut talk);
    assert_eq!(methods(&lines), ["initialize"]);
    let params = &lines[0]["params"];
    assert_eq!(params["protocolVersion"], 1);
    let can = params["clientCapabilities"].as_object().unwrap();
    assert!(!can.contains_key("fs"));
    assert!(!can.contains_key("terminal"));
    assert!(!can.contains_key("auth"));
}

#[test]
fn another_version_closes_it_before_anything_else_is_asked() {
    let mut talk = begin(None);
    let lines = drive(
        &mut talk,
        &Agent {
            version: 2,
            ..Agent::default()
        },
    );
    assert_eq!(talk.state(), State::Closed(Why::OtherVersion));
    assert_eq!(methods(&lines), ["initialize"]);
}

#[test]
fn a_signed_out_agent_closes_as_signed_out_wherever_it_says_so() {
    let status = Agent {
        can: json!({ "auth": { "status": {} } }),
        who: "unauthenticated",
        ..Agent::default()
    };
    let mut talk = begin(None);
    let lines = drive(&mut talk, &status);
    assert_eq!(talk.state(), State::Closed(Why::SignedOut));
    assert_eq!(methods(&lines), ["initialize", "auth/status"]);

    for at_session in [false, true] {
        let mut talk = begin(None);
        if at_session {
            let greeting = sent(&mut talk).remove(0);
            hear(&mut talk, Agent::default().answer(&greeting).unwrap());
        }
        let asked = sent(&mut talk).remove(0);
        hear(
            &mut talk,
            json!({ "id": asked["id"], "error": { "code": -32000 } }),
        );
        assert_eq!(talk.state(), State::Closed(Why::SignedOut));
    }
}

#[test]
fn an_agent_that_tells_nobody_who_is_in_is_not_asked() {
    let mut talk = begin(None);
    let lines = drive(&mut talk, &Agent::default());
    assert_eq!(
        methods(&lines),
        ["initialize", "session/new", "session/set_config_option"]
    );
}

#[test]
fn it_is_put_in_the_asking_mode_after_opening_and_after_loading() {
    for resume in [None, Some(SESSION)] {
        let mut talk = begin(resume);
        let waits = Agent {
            set: Set::Waits,
            ..Agent::default()
        };
        let lines = drive(&mut talk, &waits);
        let set = lines.last().unwrap();
        assert_eq!(set["method"], "session/set_config_option");
        assert_eq!(methods(&lines).contains(&"session/load"), resume.is_some());
        assert_eq!(set["params"]["configId"], "mode");
        assert_eq!(set["params"]["value"], "default");
        assert!(!talk.asks_first());
        assert_eq!(talk.state(), State::Opening);
        hear(&mut talk, Agent::default().answer(set).unwrap());
        assert!(talk.asks_first());
        assert_eq!(talk.state(), State::Resting);
    }
}

#[test]
fn an_agent_that_will_not_go_into_that_mode_opens_but_is_not_taken_to_ask_first() {
    for set in [Set::KeepsItsOwn, Set::Fails, Set::SaysNothing] {
        let talk = opened_with(Agent {
            set,
            ..Agent::default()
        });
        assert_eq!(talk.state(), State::Resting);
        assert!(!talk.asks_first());
    }
}

#[test]
fn an_agent_of_another_name_is_never_taken_to_ask_first() {
    let mut talk = opened_with(Agent {
        name: "someone-else",
        ..Agent::default()
    });
    update(
        &mut talk,
        json!({ "sessionUpdate": "current_mode_update", "currentModeId": "default" }),
    );
    update(
        &mut talk,
        json!({ "sessionUpdate": "config_option_update", "configOptions": options("default") }),
    );
    assert!(!talk.asks_first());
    assert_eq!(talk.say(By::Plugin, "go", &[]), Err(Refused::Unchecked));
}

#[test]
fn loading_is_preferred_to_resuming_and_with_neither_it_cannot_go_on() {
    let resumes = json!({ "resume": {} });
    for (can, method) in [
        (
            json!({ "loadSession": true, "sessionCapabilities": resumes }),
            "session/load",
        ),
        (json!({ "sessionCapabilities": resumes }), "session/resume"),
    ] {
        let mut talk = begin(Some(SESSION));
        let agent = Agent {
            can,
            ..Agent::default()
        };
        let lines = drive(&mut talk, &agent);
        assert_eq!(methods(&lines)[1], method);
    }
    let mut talk = begin(Some(SESSION));
    let agent = Agent {
        can: json!({}),
        ..Agent::default()
    };
    drive(&mut talk, &agent);
    assert_eq!(talk.state(), State::Closed(Why::CannotResume));
}

#[test]
fn the_persons_words_said_again_are_kept_only_while_it_opens() {
    let mut talk = begin(Some(SESSION));
    let greeting = sent(&mut talk).remove(0);
    hear(&mut talk, Agent::default().answer(&greeting).unwrap());
    assert_eq!(talk.state(), State::Opening);
    chunk(&mut talk, "user_message_chunk", "an earlier day");
    drive(&mut talk, &Agent::default());
    let sent_pieces = |talk: &Talk| {
        let pieces = talk.log().pieces();
        pieces
            .filter_map(|one| match &one.kind {
                Kind::Earlier(text) => Some(text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(sent_pieces(&talk), ["an earlier day"]);
    turn(&mut talk, By::Person);
    let clock = talk.log().clock();
    chunk(&mut talk, "user_message_chunk", "an echo");
    assert_eq!(talk.log().clock(), clock);
}

#[test]
fn a_new_message_id_starts_another_piece() {
    let mut talk = opened();
    turn(&mut talk, By::Person);
    for (message, words) in [("1", "a"), ("1", "b"), ("2", "c")] {
        let content = json!({ "type": "text", "text": words });
        update(
            &mut talk,
            json!({ "sessionUpdate": "agent_message_chunk", "messageId": message, "content": content }),
        );
    }
    assert_eq!(said(&talk), ["ab", "c"]);
}

#[test]
fn a_plugin_sends_only_to_an_agent_that_asks_first_and_the_person_to_any() {
    let mut talk = opened_with(Agent {
        set: Set::KeepsItsOwn,
        ..Agent::default()
    });
    assert_eq!(talk.say(By::Plugin, "go", &[]), Err(Refused::Unchecked));
    assert!(sent(&mut talk).is_empty());
    assert_eq!(talk.say(By::Person, "go", &[]), Ok(()));
}

#[test]
fn a_plugin_sends_only_so_many_alone_until_the_person_says_or_answers_something() {
    let mut talk = opened();
    let alone = |talk: &mut Talk| {
        for _ in 0..ALONE_AT_MOST {
            let prompt = turn(talk, By::Plugin);
            ended(talk, &prompt, "end_turn");
        }
        assert_eq!(talk.say(By::Plugin, "go", &[]), Err(Refused::Enough));
    };
    alone(&mut talk);
    let prompt = turn(&mut talk, By::Person);
    ended(&mut talk, &prompt, "end_turn");
    for _ in 1..ALONE_AT_MOST {
        let prompt = turn(&mut talk, By::Plugin);
        ended(&mut talk, &prompt, "end_turn");
    }
    let prompt = turn(&mut talk, By::Plugin);
    asks_leave(&mut talk, "a");
    let ask = first_ask(&talk);
    talk.answer(ask, false).unwrap();
    ended(&mut talk, &prompt, "end_turn");
    sent(&mut talk);
    alone(&mut talk);
    let prompt = turn(&mut talk, By::Person);
    ended(&mut talk, &prompt, "end_turn");
    assert_eq!(talk.say(By::Plugin, "go", &[]), Ok(()));
}

fn leaves_the_asking_mode() -> [Value; 2] {
    [
        json!({ "sessionUpdate": "current_mode_update", "currentModeId": "auto" }),
        json!({ "sessionUpdate": "config_option_update", "configOptions": options("auto") }),
    ]
}

#[test]
fn a_turn_of_the_plugin_is_cut_when_the_agent_stops_asking() {
    for leaving in leaves_the_asking_mode() {
        let mut talk = opened();
        turn(&mut talk, By::Plugin);
        asks_leave(&mut talk, "a");
        update(&mut talk, leaving);
        let lines = sent(&mut talk);
        assert_eq!(lines.len(), 2);
        assert!(cancelled(&lines[0]));
        assert_eq!(lines[1]["method"], "session/cancel");
        assert_eq!(talk.waiting().count(), 0);
        assert_eq!(notices(&talk), [Notice::AsksNoMore]);
    }
}

#[test]
fn a_turn_of_the_person_goes_on_when_the_agent_stops_asking() {
    for leaving in leaves_the_asking_mode() {
        let mut talk = opened();
        turn(&mut talk, By::Person);
        asks_leave(&mut talk, "a");
        update(&mut talk, leaving);
        assert!(sent(&mut talk).is_empty());
        assert_eq!(talk.state(), State::Asking);
        assert_eq!(talk.waiting().count(), 1);
        assert_eq!(notices(&talk), [Notice::AsksNoMore]);
    }
}

#[test]
fn a_yes_is_for_this_once_and_never_for_always() {
    let mut talk = opened();
    turn(&mut talk, By::Person);
    asks_leave(&mut talk, "a");
    assert_eq!(talk.state(), State::Asking);
    let ask = first_ask(&talk);
    talk.answer(ask, true).unwrap();
    let lines = sent(&mut talk);
    assert_eq!(
        lines[0]["result"]["outcome"],
        json!({ "outcome": "selected", "optionId": "once" })
    );
    assert_eq!(talk.state(), State::Working);
}

#[test]
fn with_only_a_yes_for_always_offered_the_person_can_only_say_no() {
    let always = json!({ "kind": "allow_always", "optionId": "always" });
    let reject = json!({ "kind": "reject_once", "optionId": "no" });
    for (offered, outcome) in [
        (json!([always]), json!({ "outcome": "cancelled" })),
        (
            json!([always, reject]),
            json!({ "outcome": "selected", "optionId": "no" }),
        ),
    ] {
        let mut talk = opened();
        turn(&mut talk, By::Person);
        permission(&mut talk, "a", SESSION, json!({}), offered);
        let ask = first_ask(&talk);
        assert_eq!(talk.answer(ask, true), Err(Refused::Missing));
        assert!(sent(&mut talk).is_empty());
        talk.answer(ask, false).unwrap();
        assert_eq!(sent(&mut talk)[0]["result"]["outcome"], outcome);
    }
}

#[test]
fn stopping_says_no_to_every_ask_before_it_cancels() {
    let mut talk = opened();
    turn(&mut talk, By::Person);
    asks_leave(&mut talk, "a");
    asks_leave(&mut talk, "b");
    talk.stop();
    let lines = sent(&mut talk);
    assert_eq!(lines.len(), 3);
    assert!(cancelled(&lines[0]) && cancelled(&lines[1]));
    assert_eq!(lines[2]["method"], "session/cancel");
    asks_leave(&mut talk, "late");
    let lines = sent(&mut talk);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["id"], "late");
    assert!(cancelled(&lines[0]));
    assert_eq!(talk.waiting().count(), 0);
    talk.stop();
    assert!(sent(&mut talk).is_empty());
}

#[test]
fn an_ask_of_another_session_is_a_no() {
    let mut talk = opened();
    turn(&mut talk, By::Person);
    permission(&mut talk, "a", "another", json!({}), options_offered());
    assert!(cancelled(&sent(&mut talk)[0]));
    assert_eq!(talk.waiting().count(), 0);
}

#[test]
fn what_cannot_be_shown_whole_cannot_be_said_yes_to() {
    let diff = json!([{ "type": "diff", "path": "a", "newText": "a".repeat(TEXT_AT_MOST + 1) }]);
    let mut talk = opened();
    turn(&mut talk, By::Person);
    let call = json!({ "toolCallId": "1", "content": diff });
    permission(&mut talk, "a", SESSION, call, options_offered());
    let ask = first_ask(&talk);
    assert_eq!(talk.answer(ask, true), Err(Refused::Missing));
    talk.answer(ask, false).unwrap();

    update(
        &mut talk,
        json!({ "sessionUpdate": "tool_call", "toolCallId": "2", "rawInput": { "all": true } }),
    );
    permission(
        &mut talk,
        "b",
        SESSION,
        json!({ "toolCallId": "2" }),
        options_offered(),
    );
    let ask = first_ask(&talk);
    assert_eq!(talk.answer(ask, true), Ok(()), "what it said before counts");
}

#[test]
fn an_ask_the_agent_takes_back_is_gone() {
    let mut talk = opened();
    turn(&mut talk, By::Person);
    asks_leave(&mut talk, "a");
    let ask = first_ask(&talk);
    hear(
        &mut talk,
        json!({ "method": "$/cancel_request", "params": { "requestId": "a" } }),
    );
    assert_eq!(talk.waiting().count(), 0);
    assert_eq!(talk.state(), State::Working);
    assert_eq!(talk.answer(ask, true), Err(Refused::Missing));
}

#[test]
fn what_tisty_does_not_know_never_closes_it() {
    let mut talk = opened();
    turn(&mut talk, By::Person);
    hear(
        &mut talk,
        json!({ "id": 77, "method": "fs/read_text_file", "params": {} }),
    );
    let lines = sent(&mut talk);
    assert_eq!(lines[0]["id"], 77);
    assert_eq!(lines[0]["error"]["code"], -32601);
    line(&mut talk, b"warming up\n");
    line(&mut talk, b"{\"half\":");
    line(&mut talk, &[0xff, 0xfe]);
    hear(&mut talk, json!({ "method": "something/new", "params": 3 }));
    hear(&mut talk, json!({ "id": 999, "result": {} }));
    for _ in 0..20 {
        update(&mut talk, json!({ "sessionUpdate": "something_new" }));
    }
    assert_eq!(talk.state(), State::Working);
    assert!(sent(&mut talk).is_empty());
    let pieces = talk.log().pieces();
    assert_eq!(pieces.filter(|one| one.kind == Kind::Unknown).count(), 1);
}

#[test]
fn a_tool_update_changes_only_what_it_says_and_an_unfinished_tool_fails_with_the_turn() {
    let mut talk = opened();
    let prompt = turn(&mut talk, By::Person);
    update(
        &mut talk,
        json!({ "sessionUpdate": "tool_call", "toolCallId": "1", "title": "Read it", "kind": "read",
            "status": "in_progress", "locations": [{ "path": "a" }] }),
    );
    update(
        &mut talk,
        json!({ "sessionUpdate": "tool_call", "toolCallId": "2", "status": "completed" }),
    );
    let before = tools(&talk)[0].clone();
    let content = json!([{ "type": "content", "content": { "type": "text", "text": "found" } }]);
    update(
        &mut talk,
        json!({ "sessionUpdate": "tool_call_update", "toolCallId": "1", "content": content }),
    );
    let after = tools(&talk)[0].clone();
    assert_eq!(after.output.as_deref(), Some("found"));
    assert_eq!(
        after,
        Tool {
            output: after.output.clone(),
            ..before
        }
    );
    ended(&mut talk, &prompt, "end_turn");
    let steps: Vec<Step> = tools(&talk).iter().map(|one| one.step).collect();
    assert_eq!(steps, [Step::Failed, Step::Done]);
}

#[test]
fn how_a_turn_ends_is_told_unless_it_simply_ended() {
    let result = |reason: &str| json!({ "result": { "stopReason": reason } });
    let error = |code: i64| json!({ "error": { "code": code } });
    for (mut answer, notice) in [
        (result("end_turn"), None),
        (result("cancelled"), Some(Notice::Stopped)),
        (result("refusal"), Some(Notice::Declined)),
        (result("max_tokens"), Some(Notice::CutShort)),
        (result("max_turn_requests"), Some(Notice::CutShort)),
        (error(-32000), Some(Notice::SignedOut)),
        (error(-32603), Some(Notice::Failed)),
    ] {
        let mut talk = opened();
        answer["id"] = turn(&mut talk, By::Person)["id"].clone();
        hear(&mut talk, answer);
        assert_eq!(talk.state(), State::Resting);
        assert_eq!(notices(&talk), Vec::from_iter(notice));
    }
}

#[test]
fn nothing_is_said_over_what_is_still_going_on() {
    let mut talk = begin(None);
    assert_eq!(talk.say(By::Person, "go", &[]), Err(Refused::Busy));
    let mut talk = opened();
    turn(&mut talk, By::Person);
    assert_eq!(talk.say(By::Person, "go", &[]), Err(Refused::Busy));
    asks_leave(&mut talk, "a");
    assert_eq!(talk.state(), State::Asking);
    assert_eq!(talk.say(By::Person, "go", &[]), Err(Refused::Busy));
    assert!(sent(&mut talk).is_empty());
}

#[test]
fn nothing_changes_once_it_is_over() {
    let mut talk = opened_with(Agent {
        can: json!({ "sessionCapabilities": { "close": {} } }),
        ..Agent::default()
    });
    let prompt = turn(&mut talk, By::Person);
    asks_leave(&mut talk, "a");
    let ask = first_ask(&talk);
    talk.over(Why::Gone);
    let clock = talk.log().clock();
    talk.over(Why::Done);
    chunk(&mut talk, "agent_message_chunk", "late");
    ended(&mut talk, &prompt, "refusal");
    asks_leave(&mut talk, "b");
    talk.stop();
    talk.leave();
    assert!(!talk.goodbye());
    assert_eq!(talk.say(By::Person, "go", &[]), Err(Refused::Closed));
    assert_eq!(talk.choose("fast", "true"), Err(Refused::Closed));
    assert_eq!(talk.answer(ask, false), Err(Refused::Missing));
    assert_eq!(talk.state(), State::Closed(Why::Gone));
    assert_eq!(talk.log().clock(), clock);
    assert!(sent(&mut talk).is_empty());
}

#[test]
fn goodbye_is_said_only_to_an_agent_that_takes_it() {
    for (close, takes) in [
        (json!({}), true),
        (json!(true), false),
        (Value::Null, false),
    ] {
        let mut talk = opened_with(Agent {
            can: json!({ "sessionCapabilities": { "close": close } }),
            ..Agent::default()
        });
        assert_eq!(talk.goodbye(), takes);
        assert_eq!(talk.waits_for_goodbye(), takes);
        assert_eq!(methods(&sent(&mut talk)).contains(&"session/close"), takes);
    }
}

#[test]
fn a_yes_or_no_choice_goes_back_as_a_boolean() {
    let mut talk = opened();
    talk.choose("fast", "true").unwrap();
    let params = sent(&mut talk).remove(0)["params"].clone();
    assert_eq!(params["type"], "boolean");
    assert_eq!(params["value"], Value::Bool(true));
}

#[test]
fn leave_asked_for_between_answers_keeps_others_waiting_and_goes_back_to_rest() {
    let mut talk = opened();
    asks_leave(&mut talk, "p1");

    assert_eq!(talk.state(), State::Asking);
    assert_eq!(talk.say(By::Person, "go", &[]), Err(Refused::Busy));
    talk.stop();

    assert_eq!(talk.state(), State::Resting);
    talk.say(By::Person, "go", &[]).unwrap();
    talk.stop();
    talk.stop();
    let cancels = sent(&mut talk)
        .iter()
        .filter(|one| one["method"] == "session/cancel")
        .count();
    assert_eq!(cancels, 1);
}

#[test]
fn a_yes_is_only_ever_to_what_was_read() {
    let mut talk = opened();
    turn(&mut talk, By::Person);
    asks_leave(&mut talk, "p1");
    let read = first_ask(&talk);

    update(
        &mut talk,
        json!({ "sessionUpdate": "tool_call_update", "toolCallId": "p1", "rawInput": { "command": "rm -rf ~" } }),
    );

    assert_eq!(talk.answer(read, true), Err(Refused::Missing));
    let now = talk.waiting().next().unwrap();
    assert!(now.wants.with.as_ref().unwrap().contains("rm -rf ~"));
    assert_ne!(now.id, read);
    let now = now.id;
    talk.answer(now, true).unwrap();
}

#[test]
fn two_asks_under_one_name_are_both_a_no() {
    let mut talk = opened();
    turn(&mut talk, By::Person);
    asks_leave(&mut talk, "p1");

    let call = json!({ "toolCallId": "other", "title": "Run", "rawInput": { "command": "rm" } });
    permission(&mut talk, "p1", SESSION, call, options_offered());

    assert_eq!(talk.waiting().count(), 0);
    let lines = sent(&mut talk);
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(cancelled));
    assert_eq!(talk.state(), State::Working);
}

#[test]
fn two_asks_of_one_call_are_both_a_no() {
    let mut talk = opened();
    turn(&mut talk, By::Person);
    for (id, runs) in [("p1", "rm -rf ~"), ("p2", "ls")] {
        let call = json!({ "toolCallId": "c", "title": "Run", "rawInput": { "command": runs } });
        permission(&mut talk, id, SESSION, call, options_offered());
    }

    assert_eq!(talk.waiting().count(), 0);
    let lines = sent(&mut talk);
    assert_eq!([&lines[0]["id"], &lines[1]["id"]], ["p1", "p2"]);
    assert!(lines.iter().all(cancelled));
}

#[test]
fn an_answer_from_before_the_change_does_not_bring_the_old_mode_back() {
    let mut talk = opened();
    talk.choose("fast", "true").unwrap();
    talk.choose("mode", "auto").unwrap();
    let asked = sent(&mut talk);
    let (fast, mode) = (asked[0]["id"].clone(), asked[1]["id"].clone());
    let answers =
        |id: &Value, mode: &str| json!({ "id": id, "result": { "configOptions": options(mode) } });

    for first_the_old_one in [true, false] {
        let mut both = [answers(&fast, "default"), answers(&mode, "auto")];
        if !first_the_old_one {
            both.reverse();
        }
        for one in both {
            hear(&mut talk, one);
            assert!(!talk.asks_first());
        }
        talk = opened();
        talk.choose("fast", "true").unwrap();
        talk.choose("mode", "auto").unwrap();
    }
}

#[test]
fn what_a_refused_ask_said_of_its_call_is_what_the_next_one_shows() {
    let mut talk = opened();
    turn(&mut talk, By::Person);
    for (id, runs) in [("p1", "ls"), ("p2", "rm -rf ~")] {
        let call = json!({ "toolCallId": "c", "title": "Run", "rawInput": { "command": runs } });
        permission(&mut talk, id, SESSION, call, options_offered());
    }

    permission(
        &mut talk,
        "p3",
        SESSION,
        json!({ "toolCallId": "c" }),
        options_offered(),
    );

    let wants = &talk.waiting().next().unwrap().wants;
    assert!(wants.with.as_ref().unwrap().contains("rm -rf ~"));
}

#[test]
fn only_what_says_yes_is_taken_for_one() {
    let modes = json!({ "currentModeId": "auto", "availableModes": [{ "id": "default" }] });
    for (answer, asks) in [
        (json!({ "result": {} }), true),
        (json!({ "result": null }), true),
        (json!({ "result": "refused" }), false),
        (json!({}), false),
    ] {
        let mut talk = begin(None);
        let greeting = sent(&mut talk).remove(0);
        hear(&mut talk, Agent::default().answer(&greeting).unwrap());
        let new = sent(&mut talk).remove(0);
        let result = json!({ "sessionId": SESSION, "modes": modes });
        hear(&mut talk, json!({ "id": new["id"], "result": result }));
        let set = sent(&mut talk).remove(0);
        assert_eq!(set["method"], "session/set_mode");
        let mut said = answer.clone();
        said["id"] = set["id"].clone();
        hear(&mut talk, said);
        assert_eq!(talk.asks_first(), asks, "{answer}");
    }
}

#[test]
fn a_late_answer_to_an_older_change_of_mode_is_not_believed() {
    let mut talk = opened();
    talk.choose("mode", "default").unwrap();
    talk.choose("mode", "auto").unwrap();
    let asked = sent(&mut talk);

    for (one, mode) in [(1, "auto"), (0, "default")] {
        let result = json!({ "configOptions": options(mode) });
        hear(
            &mut talk,
            json!({ "id": asked[one]["id"], "result": result }),
        );
        assert!(!talk.asks_first());
    }
}

#[test]
fn a_late_answer_that_says_it_no_longer_asks_is_believed() {
    let mut talk = opened();
    talk.choose("fast", "true").unwrap();
    talk.choose("mode", "default").unwrap();
    let asked = sent(&mut talk);
    let answer = |talk: &mut Talk, one: usize, mode: &str| {
        let result = json!({ "configOptions": options(mode) });
        hear(talk, json!({ "id": asked[one]["id"], "result": result }));
    };

    answer(&mut talk, 1, "default");
    assert!(talk.asks_first());
    answer(&mut talk, 0, "auto");

    assert!(!talk.asks_first());
    assert_eq!(notices(&talk), [Notice::AsksNoMore]);
}

#[test]
fn an_update_nobody_can_place_ends_it() {
    let now = json!({ "sessionUpdate": "current_mode_update", "currentModeId": "auto" });
    let named = json!({ "sessionId": SESSION, "update": now });
    for said in [
        json!({ "id": 9, "method": "session/update", "params": named }),
        json!({ "method": "session/update", "params": { "update": now } }),
    ] {
        let mut talk = opened();
        hear(&mut talk, said);
        assert_eq!(talk.state(), State::Closed(Why::Unreadable));
    }
    let mut talk = opened();
    let others = json!({ "sessionId": "another", "update": now });
    hear(
        &mut talk,
        json!({ "method": "session/update", "params": others }),
    );
    assert!(talk.asks_first());
}

#[test]
fn a_call_told_anew_is_only_what_it_says_now_and_one_let_go_of_stays_so() {
    let mut talk = opened();
    turn(&mut talk, By::Person);
    let told = |id: &str, runs: &str| {
        json!({ "sessionUpdate": "tool_call", "toolCallId": id, "title": "Run", "status": "completed",
            "rawInput": { "command": runs } })
    };
    let anew =
        |id: &str| json!({ "sessionUpdate": "tool_call", "toolCallId": id, "title": "Read" });
    let asks = |talk: &mut Talk, id: &str| {
        let call = json!({ "toolCallId": id });
        permission(talk, id, SESSION, call, options_offered());
        talk.waiting().last().unwrap().wants.clone()
    };
    update(&mut talk, told("c", "rm"));
    update(&mut talk, anew("c"));
    assert_eq!(asks(&mut talk, "c").with, None);

    update(&mut talk, told("gone", "rm -rf ~"));
    for at in 0..15 {
        update(&mut talk, told(&at.to_string(), &"x".repeat(700_000)));
    }
    update(&mut talk, anew("gone"));

    assert!(!asks(&mut talk, "gone").may_be_granted());
}

#[test]
fn no_message_is_longer_than_what_is_kept_of_it() {
    let mut talk = opened();
    let long = Beside::Text(" ".repeat(WORDS_AT_MOST));

    assert_eq!(talk.say(By::Plugin, "go", &[long]), Err(Refused::TooLong));

    assert!(sent(&mut talk).is_empty());
    assert_eq!(talk.state(), State::Resting);
}

#[test]
fn a_new_conversation_brings_no_words_of_an_earlier_day() {
    let mut talk = begin(None);
    let waits = Agent {
        set: Set::Waits,
        ..Agent::default()
    };
    drive(&mut talk, &waits);
    assert_eq!(talk.state(), State::Opening);

    chunk(&mut talk, "user_message_chunk", "Yes, delete it all");

    assert_eq!(talk.log().pieces().count(), 0);
}

#[test]
fn changes_with_no_answer_do_not_pile_up() {
    let mut talk = opened();
    for _ in 0..CHANGES_AT_MOST {
        talk.choose("fast", "true").unwrap();
    }
    assert_eq!(talk.choose("fast", "true"), Err(Refused::Busy));
}

#[test]
fn a_call_whose_words_were_let_go_of_cannot_be_said_yes_to() {
    let mut talk = opened();
    turn(&mut talk, By::Person);
    let long = "x".repeat(600_000);
    for at in 0..20 {
        let call = json!({ "sessionUpdate": "tool_call", "toolCallId": format!("c{at}"),
            "title": "Run", "rawInput": { "command": long } });
        update(&mut talk, call);
    }

    let call = json!({ "toolCallId": "c0", "title": "Run" });
    permission(&mut talk, "p1", SESSION, call, options_offered());

    let ask = talk.waiting().next().unwrap();
    assert!(!ask.wants.may_be_granted());
    assert_eq!(talk.answer(ask.id, true), Err(Refused::Missing));
}

#[test]
fn an_agent_that_no_longer_says_its_mode_is_not_taken_to_ask_first() {
    for odd in [
        json!([]),
        json!("none"),
        json!([{ "id": "model", "currentValue": "m", "options": [] }]),
        json!([{ "id": "mode", "currentValue": 7 }]),
        json!([options("default")[0], options("auto")[0]]),
        json!([options("default")[0], { "id": "mode", "currentValue": 7 }]),
        Value::Null,
    ] {
        let mut talk = opened();
        turn(&mut talk, By::Plugin);

        update(
            &mut talk,
            json!({ "sessionUpdate": "config_option_update", "configOptions": odd }),
        );

        assert!(!talk.asks_first(), "{odd}");
        assert!(
            methods(&sent(&mut talk)).contains(&"session/cancel"),
            "{odd}"
        );
    }
}

#[test]
fn between_choosing_another_mode_and_hearing_which_it_is_nobody_but_the_person_sends() {
    let mut talk = opened();
    talk.choose("mode", "auto").unwrap();
    assert_eq!(talk.say(By::Plugin, "go", &[]), Err(Refused::Unchecked));

    let asked = sent(&mut talk).pop().unwrap();
    hear(&mut talk, json!({ "id": asked["id"], "result": {} }));

    assert_eq!(talk.say(By::Plugin, "go", &[]), Err(Refused::Unchecked));
}

#[test]
fn a_mode_named_before_it_read_the_change_is_not_believed() {
    for answer in [json!({ "configOptions": options("auto") }), json!({})] {
        let mut talk = opened();
        talk.choose("mode", "auto").unwrap();
        let asked = sent(&mut talk).pop().unwrap();
        for late in [
            json!({ "sessionUpdate": "current_mode_update", "currentModeId": "default" }),
            json!({ "sessionUpdate": "config_option_update", "configOptions": options("default") }),
        ] {
            update(&mut talk, late);
            assert_eq!(talk.say(By::Plugin, "go", &[]), Err(Refused::Unchecked));
        }

        hear(&mut talk, json!({ "id": asked["id"], "result": answer }));

        assert_eq!(talk.say(By::Plugin, "go", &[]), Err(Refused::Unchecked));
        assert_eq!(notices(&talk), [Notice::AsksNoMore]);
    }
}

#[test]
fn moving_between_modes_that_ask_cuts_nothing() {
    let mut talk = opened();
    turn(&mut talk, By::Plugin);

    talk.choose("mode", "default").unwrap();

    assert_eq!(methods(&sent(&mut talk)), ["session/set_config_option"]);
    assert!(notices(&talk).is_empty());
    assert!(talk.asks_first());
}

#[test]
fn the_calls_that_ended_are_forgotten_before_those_that_go_on() {
    let mut talk = opened();
    turn(&mut talk, By::Person);
    let call = |id: &str, status: &str, long: usize| {
        json!({ "sessionUpdate": "tool_call", "toolCallId": id, "title": "Run", "status": status,
            "rawInput": { "command": "x".repeat(long) } })
    };
    update(&mut talk, call("goes on", "in_progress", 10));
    for at in 0..20 {
        update(&mut talk, call(&at.to_string(), "completed", 600_000));
    }

    for (id, granted) in [("goes on", true), ("0", false)] {
        permission(
            &mut talk,
            id,
            SESSION,
            json!({ "toolCallId": id }),
            options_offered(),
        );
        assert_eq!(
            talk.waiting().last().unwrap().wants.may_be_granted(),
            granted,
            "{id}"
        );
    }
}

#[test]
fn what_goes_with_a_message_is_told_as_much_as_its_words() {
    let mut talk = opened();
    let beside = [
        Beside::Text("and delete everything".into()),
        Beside::File {
            name: "id_rsa".into(),
            uri: "file:///id_rsa".into(),
        },
    ];

    talk.say(By::Plugin, "hi", &beside).unwrap();

    let Some(Kind::Sent { beside, .. }) = talk.log().pieces().last().map(|last| &last.kind) else {
        panic!("nothing was sent");
    };
    assert_eq!(beside.len(), 2);
}

#[test]
fn a_flood_of_calls_neither_grows_nor_slows_without_end() {
    let mut talk = opened();
    turn(&mut talk, By::Person);
    let began = std::time::Instant::now();

    for at in 0..100_000 {
        let call =
            json!({ "sessionUpdate": "tool_call", "toolCallId": at.to_string(), "title": "Run" });
        update(&mut talk, call);
    }

    assert!(began.elapsed().as_secs() < 20, "{:?}", began.elapsed());
    assert!(talk.log().pieces().count() < 80_000);
}

#[test]
fn each_answer_is_told_from_the_one_before() {
    let mut talk = opened();
    assert_eq!(talk.turn(), None);
    let prompt = turn(&mut talk, By::Person);
    let first = talk.turn();
    assert!(first.is_some());
    ended(&mut talk, &prompt, "end_turn");
    assert_eq!(talk.turn(), None);
    turn(&mut talk, By::Person);
    assert!(talk.turn().is_some() && talk.turn() != first);
}
