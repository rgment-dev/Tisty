use std::path::Path;

use serde_json::{Value, json};

use super::*;
use crate::model::DocId;
use crate::scripts::answers::{Asked, Reply};

const ALL: [&str; 10] = [
    "antigravity",
    "claude-code",
    "codex",
    "copilot",
    "cursor",
    "devin",
    "factory",
    "gemini-cli",
    "opencode",
    "qwen",
];
const SCRIPT: &str = "exit 2\n";

fn yes(event: &str, agents: &[&str]) -> HookYes {
    HookYes {
        print: "the words".into(),
        name: "guard.sh".into(),
        script: crate::attach::printed(SCRIPT.as_bytes()),
        event: event.into(),
        tools: "any".into(),
        timeout: 5,
        agents: agents.iter().map(|one| (*one).to_string()).collect(),
    }
}

fn doc() -> Thing {
    Thing::Doc(DocId::generate())
}

fn wanted(event: &str, agents: &[&str]) -> Wanted {
    script_of(&yes(event, agents), SCRIPT.as_bytes(), doc()).unwrap()
}

struct Caller<'a> {
    cache: &'a Path,
    sends: Value,
    vars: &'a [&'a str],
}

impl Caller<'_> {
    // None when the script is not to run at all.
    fn told(&self, wanted: &Wanted, agent: &str, on: On, errors: &str) -> Option<Reply> {
        let line = wanted.manner.lines.iter().find(|one| one.name == agent);
        let line = line.unwrap();
        let asked = Asked {
            line: &format!("agents:guard.sh:{agent}"),
            fields: self.sends.clone(),
            var: &|name| self.vars.contains(&name),
            cache: self.cache,
        };
        let rows = asked.table(&line.answers).unwrap().rows.as_ref()?;
        asked.reply(rows, on, b"own output", errors.as_bytes())
    }
}

fn said(reply: &Reply) -> Option<String> {
    (!reply.output.is_empty()).then(|| String::from_utf8(reply.output.clone()).unwrap())
}

#[test]
fn each_assistant_is_answered_as_its_hook_always_answered_it() {
    let cache = tempfile::tempdir().unwrap();
    let caller = Caller {
        cache: cache.path(),
        sends: json!({}),
        vars: &[],
    };
    let why = "it says \"no\"\n{{errors:json}} ñ";
    for id in ALL {
        let client = Client::named(id).unwrap();
        let told = |event, on, errors| caller.told(&wanted(event, &ALL), id, on, errors).unwrap();

        let denied = told("before-tool", On::Code(2), why);
        assert_eq!(said(&denied), Some(client.denied(why)), "{id}");
        assert!(denied.stops && denied.errors.is_empty() && denied.code == Some(0));
        let silent = told("before-tool", On::Code(2), " \n");
        let stood_in = client.denied("The hook guard.sh stopped this call.");
        assert_eq!(said(&silent), Some(stood_in), "{id}");

        let slow = late_start("guard.sh", 5);
        let started = said(&told("start", On::Late, ""));
        assert_eq!(started, Some(client.started(&slow)), "{id}");
        let slow = late("guard.sh", 5);
        let before = said(&told("before-tool", On::Late, ""));
        assert_eq!(before, client.let_through(&slow), "{id}");
        let after = said(&told("after-tool", On::Late, ""));
        assert_eq!(after, client.after_shell(&slow), "{id}");

        let stopped = down("guard.sh", None);
        let after = said(&told("after-tool", On::NotRun, ""));
        assert_eq!(after, client.after_shell(&stopped), "{id}");
    }
}

#[test]
fn only_a_block_answers_and_any_other_end_goes_on_with_what_it_was_told_aside() {
    let cache = tempfile::tempdir().unwrap();
    let caller = Caller {
        cache: cache.path(),
        sends: json!({ "session_id": "s" }),
        vars: &[],
    };
    for event in Event::ALL {
        let wanted = wanted(event.word(), &ALL);
        for id in ALL {
            let fine = caller.told(&wanted, id, On::Code(0), "chatter").unwrap();
            assert!(fine.output.is_empty() && fine.errors.is_empty() && !fine.stops);
            let broke = caller.told(&wanted, id, On::Code(1), "chatter").unwrap();
            assert!(broke.output.is_empty() && broke.code == Some(0) && !broke.stops);
            assert_eq!(
                String::from_utf8(broke.errors).unwrap(),
                "Tisty: the hook guard.sh ended with an error, so it checked nothing.\n"
            );
            let blocks = caller.told(&wanted, id, On::Code(2), "chatter").unwrap();
            let acts = matches!(event, Event::BeforeTool | Event::Stop);
            assert_eq!(!blocks.output.is_empty(), acts, "{id} {event:?}");
        }
    }
}

#[test]
fn a_turn_is_handed_back_once_and_again_only_after_another_end() {
    let cache = tempfile::tempdir().unwrap();
    let wanted = wanted("stop", &["cursor", "claude-code"]);
    let caller = |sends| Caller {
        cache: cache.path(),
        sends,
        vars: &[],
    };
    let cursor = caller(json!({ "conversation_id": "c" }));
    let blocks = || {
        said(
            &cursor
                .told(&wanted, "cursor", On::Code(2), "go on")
                .unwrap(),
        )
    };
    assert_eq!(blocks(), Some(Client::Cursor.handed_back("go on")));
    assert_eq!(blocks(), None);
    assert!(blocks().is_some());
    cursor.told(&wanted, "cursor", On::Code(0), "").unwrap();
    assert!(blocks().is_some());

    for (again, told) in [(false, true), (true, false)] {
        let claude = caller(json!({ "session_id": "s", "stop_hook_active": again }));
        let reply = claude.told(&wanted, "claude-code", On::Code(2), "go on");
        assert_eq!(said(&reply.unwrap()).is_some(), told);
    }
    let unnamed = caller(json!({}));
    let reply = unnamed.told(&wanted, "cursor", On::Code(2), "go on");
    assert_eq!(said(&reply.unwrap()), None);
}

#[test]
fn one_that_cannot_start_is_told_once_to_each_session_and_subagent() {
    let cache = tempfile::tempdir().unwrap();
    let wanted = wanted("before-tool", &["claude-code"]);
    let told = |sends| {
        let caller = Caller {
            cache: cache.path(),
            sends,
            vars: &[],
        };
        let reply = caller.told(&wanted, "claude-code", On::NotRun, "");
        said(&reply.unwrap()).is_some()
    };
    assert!(told(json!({ "session_id": "s" })));
    assert!(!told(json!({ "session_id": "s" })));
    assert!(told(json!({ "session_id": "s", "agent_id": "a" })));
    assert!(told(json!({})) && told(json!({})));
}

#[test]
fn claude_codes_entry_answers_whoever_runs_it_and_cursor_only_once() {
    let cache = tempfile::tempdir().unwrap();
    let caller = |sends, vars| Caller {
        cache: cache.path(),
        sends,
        vars,
    };
    let alone = wanted("before-tool", &["claude-code"]);
    let both = wanted("before-tool", &["claude-code", "cursor"]);
    let ends = On::Code(2);

    let cursor = caller(json!({ "cursor_version": "3.2" }), &[]);
    let reply = cursor.told(&alone, "claude-code", ends, "no").unwrap();
    assert_eq!(said(&reply), Some(Client::Cursor.denied("no")));
    assert_eq!(cursor.told(&both, "claude-code", ends, "no"), None);

    let devin = [DEVIN_DIR];
    let reply = caller(json!({}), &devin).told(&alone, "claude-code", ends, "no");
    assert_eq!(said(&reply.unwrap()), Some(Client::Devin.denied("no")));
    let own = caller(json!({ "transcript_path": "t" }), &devin);
    let reply = own.told(&alone, "claude-code", ends, "no").unwrap();
    assert_eq!(said(&reply), Some(Client::ClaudeCode.denied("no")));
    let own = caller(json!({}), &[DEVIN_DIR, CLAUDE_DIR]);
    let reply = own.told(&alone, "claude-code", ends, "no").unwrap();
    assert_eq!(said(&reply), Some(Client::ClaudeCode.denied("no")));
}

#[test]
fn it_is_the_very_script_with_its_time_its_document_and_a_line_for_each_assistant() {
    let of = doc();
    let agents = ["copilot", "copilot@work", "claude-code"];
    let yes = yes("after-tool", &agents);
    let wanted = script_of(&yes, SCRIPT.as_bytes(), of.clone()).unwrap();
    assert_eq!(
        (wanted.owner.as_str(), wanted.name.as_str()),
        ("agents", "guard.sh")
    );
    assert_eq!((wanted.script.as_str(), wanted.seconds), (SCRIPT, 5));
    assert_eq!((&wanted.place, &wanted.distro), (&None, &None));
    assert!(wanted.manner.where_called && wanted.manner.keeps.contains("NODE_OPTIONS"));
    assert_eq!(wanted.manner.of, Some(of));
    let lines: Vec<&str> = wanted
        .manner
        .lines
        .iter()
        .map(|one| one.name.as_str())
        .collect();
    assert_eq!(lines, ["claude-code", "copilot"]);
    for line in &wanted.manner.lines {
        assert_eq!(line.vars["TISTY_HOOK_EVENT"], "after-tool");
        assert_eq!(line.vars["TISTY_HOOK_AGENT"], line.name);
    }
}

#[test]
fn what_is_not_what_the_person_approved_or_no_script_could_be_stays_a_hook() {
    let of = || doc();
    let good = yes("stop", &["codex"]);
    assert!(script_of(&good, SCRIPT.as_bytes(), of()).is_some());
    assert!(script_of(&good, b"exit 0\n", of()).is_none());

    let bytes = b"echo \xff\n";
    let unread = HookYes {
        script: crate::attach::printed(bytes),
        ..good.clone()
    };
    assert!(script_of(&unread, bytes, of()).is_none());

    let changed = |change: fn(&mut HookYes)| {
        let mut one = good.clone();
        change(&mut one);
        script_of(&one, SCRIPT.as_bytes(), of())
    };
    assert!(changed(|one| one.event = "later".into()).is_none());
    assert!(changed(|one| one.timeout = 0).is_none());
    assert!(changed(|one| one.agents = vec!["windsurf".into(), "codex".into()]).is_none());
    assert!(changed(|one| one.agents.clear()).is_none());
}

#[test]
fn a_hook_of_python_that_names_another_encoding_stays_a_hook() {
    let goes = |name: &str, top: &str| {
        let script = format!("{top}\nimport sys\nsys.exit(2)\n");
        let yes = HookYes {
            name: name.into(),
            script: crate::attach::printed(script.as_bytes()),
            ..yes("before-tool", &["claude-code"])
        };
        script_of(&yes, script.as_bytes(), doc()).is_some()
    };
    for top in [
        "# -*- coding: latin-1 -*-",
        "#!/usr/bin/env python3\r\n# -*- coding: latin-1 -*-\r",
        "#!/usr/bin/env python3\n# vim: set fileencoding=utf8 :",
        "# encoding=cp1252",
    ] {
        assert!(!goes("guard.py", top), "{top}");
        assert!(goes("guard.sh", top), "{top}");
    }
    for top in [
        "import os",
        "# -*- coding: utf-8 -*-",
        "#!/usr/bin/env python3\n# coding: UTF_8",
        "# one\n# two\n# three\n# four\n# coding: latin-1",
    ] {
        assert!(goes("guard.py", top), "{top}");
    }
}
