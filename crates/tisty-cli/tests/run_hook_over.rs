use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::{Duration, Instant};

use serde_json::json;
use tisty_core::agents::hook_script::OWNER;
use tisty_core::agents::hooks_went::{Ground, HooksWent, Plugin};
use tisty_core::agents::{Event, HookYes};
use tisty_core::event::Thing;
use tisty_core::model::DocId;
use tisty_core::scripts::{self, Rest, set_rest};
use tisty_plugin::record::{Installed, RECORDS};

use crate::run_hook::{AGENTS, Home, by_shell, denying, name, passing};

const KEEP: &str = "processes.keep";

impl Home {
    fn plugins(&self) -> PathBuf {
        self.data().with_file_name("config").join("private/plugins")
    }

    fn has_agents(&self, granted: &[&str]) {
        let granted: Vec<_> = granted
            .iter()
            .map(|id| json!({ "id": id, "required": false, "reach": "everything" }))
            .collect();
        let record = json!({
            "id": OWNER, "name": "Agents", "version": "1.1.0", "api": "1.1.0", "print": "abc",
            "provenance": "reviewed-to-change-tisty", "declared": granted, "granted": granted,
        });
        let said = record.to_string().into_bytes();
        assert!(Installed::read(&said).is_some());
        std::fs::create_dir_all(self.plugins().join(RECORDS)).unwrap();
        let at = self.plugins().join(RECORDS).join(format!("{OWNER}.json"));
        std::fs::write(at, said).unwrap();
    }

    fn goes_over(&self) {
        self.has_agents(&[KEEP]);
        let (data, plugins) = (self.data(), self.plugins());
        let here = tisty_core::machine::here().unwrap();
        let out = |_: &HookYes| false;
        let ground = Ground {
            data: &data,
            home: &plugins,
            here: &here,
            plugin: Plugin::Keeps,
            out: Some(&out),
            took: &|_, _| Vec::new(),
        };
        let mut went = HooksWent::open(&data, &here).unwrap();
        let of = Thing::Doc(DocId::from(7));
        went.go(&ground, name(), of).unwrap();
    }

    fn told(&self, agent: &str, heard: &str) -> (String, String) {
        let out = self.hook_named(name(), agent, heard);
        assert!(out.status.success(), "{out:?}");
        both(&out)
    }
}

fn both(out: &Output) -> (String, String) {
    let text = |said: &[u8]| String::from_utf8_lossy(said).into_owned();
    (text(&out.stdout), text(&out.stderr))
}

fn nothing() -> (String, String) {
    (String::new(), String::new())
}

fn files_in(at: &Path, all: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
        match entry.path() {
            at if at.is_dir() => files_in(&at, all),
            at => all.push(at),
        }
    }
}

#[test]
fn each_assistant_hears_the_same_of_a_hook_that_went_over() {
    let ways = [
        (Event::BeforeTool, denying()),
        (Event::BeforeTool, "exit 1\n"),
        (Event::Stop, denying()),
        (Event::AfterTool, passing()),
        (Event::Start, denying()),
    ];
    for (event, script) in ways {
        let home = Home::new();
        home.registers(script, event, &AGENTS, 30);
        let agents = match event {
            Event::BeforeTool => &AGENTS[..],
            _ => &AGENTS[..3],
        };
        let all = |session: &str| -> Vec<_> {
            let heard = |agent: &str| json!({ "session_id": format!("{session} {agent}"), "tool_name": "Bash" });
            agents
                .iter()
                .map(|one| home.told(one, &heard(one).to_string()))
                .collect()
        };
        let was = all("before");
        home.goes_over();
        assert_eq!(all("after"), was, "{event:?}");
        if script == denying() && event != Event::Start {
            assert!(was[0].0.contains("no rm here"), "{was:?}");
        }
    }
}

#[test]
fn whatever_its_assistant_sends_it_runs_as_it_did() {
    let odd = ["", "not json", "{\"tool_name\": \"Ba", "[1]", "\u{feff}{}"];
    let home = Home::new();
    home.registers(denying(), Event::BeforeTool, &["claude-code"], 30);
    let all = || odd.map(|sent| home.told("claude-code", sent));
    let was = all();
    assert!(was[1].0.contains("no rm here"));
    home.goes_over();
    assert_eq!(all(), was);
}

#[test]
fn it_reads_what_its_assistant_sends_whoever_that_is() {
    let guards = by_shell(
        "if ([Console]::In.ReadToEnd() -match 'rm -rf') { [Console]::Error.WriteLine('no rm here'); exit 2 }; exit 3\n",
        "if grep 'rm -rf' >/dev/null; then echo 'no rm here' >&2; exit 2; fi\nexit 3\n",
    );
    for event in [Event::BeforeTool, Event::Prompt] {
        let home = Home::new();
        home.registers(guards, event, &AGENTS, 30);
        let all = || AGENTS.map(|one| home.told(one, r#"{"command":"rm -rf x"}"#));
        let was = all();
        home.goes_over();
        assert_eq!(all(), was, "{event:?}");
        for (said, aside) in was {
            assert!(!aside.contains("ended with an error"), "{aside}");
            assert_eq!(said.contains("no rm here"), event == Event::BeforeTool);
        }
    }
}

#[test]
fn it_runs_with_what_its_kind_of_script_runs_with_at_each_call() {
    let home = Home::new();
    home.registers(denying(), Event::BeforeTool, &["claude-code"], 30);
    home.goes_over();
    let mut all = Vec::new();
    files_in(&home.plugins(), &mut all);
    let mut moved = 0;
    for at in all {
        let said = std::fs::read(&at).unwrap();
        let Ok(mut said) = serde_json::from_slice::<serde_json::Value>(&said) else {
            continue;
        };
        if said.pointer("/runner/program").is_some() {
            said["runner"]["program"] = json!(home.data().join("gone"));
            std::fs::write(&at, said.to_string()).unwrap();
            moved += 1;
        }
    }
    assert_eq!(moved, 1);
    assert!(home.told("claude-code", "{}").0.contains("no rm here"));
}

#[test]
fn one_of_a_distro_with_the_same_name_runs_where_it_did() {
    let home = Home::new();
    home.registers(denying(), Event::BeforeTool, &["claude-code"], 30);
    let distro = "{00000000-1111-2222-3333-444444444444}";
    let line = [
        "run-hook",
        "--name",
        name(),
        "--agent",
        "claude-code",
        "--wsl",
        distro,
    ];
    let says = || both(&home.run(&line, "{}"));
    let was = says();
    assert!(!was.0.contains("no rm here"));
    home.goes_over();
    assert_eq!(says(), was);
}

#[test]
fn one_that_rests_or_whose_plugin_may_not_have_it_lets_the_assistant_go_on_in_silence() {
    let home = Home::new();
    home.registers(denying(), Event::BeforeTool, &["claude-code"], 30);
    home.goes_over();
    let says = || home.told("claude-code", "{}");
    assert!(says().0.contains("no rm here"));

    for rest in [Rest::Paused, Rest::Off] {
        assert!(set_rest(&home.plugins(), OWNER, name(), Some(rest)).unwrap());
        assert_eq!(says(), nothing());
        assert!(set_rest(&home.plugins(), OWNER, name(), None).unwrap());
    }

    home.has_agents(&[]);
    assert_eq!(says(), nothing());
    std::fs::remove_dir_all(home.plugins().join(RECORDS)).unwrap();
    assert_eq!(says(), nothing());

    home.has_agents(&[KEEP]);
    assert!(says().0.contains("no rm here"));
    scripts::forget(&home.plugins(), OWNER, name()).unwrap();
    assert_eq!(says(), nothing());
}

#[test]
fn one_that_cannot_start_is_told_to_the_person_at_each_call_and_to_the_assistant_once() {
    let home = Home::new();
    home.registers(denying(), Event::BeforeTool, &["claude-code"], 30);
    home.goes_over();
    let mut all = Vec::new();
    files_in(&home.plugins(), &mut all);
    all.retain(|at| std::fs::read(at).is_ok_and(|said| said == denying().as_bytes()));
    assert!(!all.is_empty());
    for at in all {
        std::fs::write(at, passing()).unwrap();
    }
    let heard = json!({ "session_id": "one" }).to_string();
    for call in 0..3 {
        let (said, aside) = home.told("claude-code", &heard);
        assert_eq!(said.contains("is not running"), call == 0, "{said}");
        assert!(aside.contains("checked nothing"), "{call}: {aside}");
    }
}

#[test]
fn what_it_leaves_running_goes_on_as_it_did() {
    let home = Home::new();
    let (at, asked) = (home.data().join("alive"), home.data().join("asked"));
    let (to, when) = (spelled(&at), spelled(&asked));
    let waits = by_shell(
        format!(
            "$c = \"while (-not (Test-Path '{when}')) {{ Start-Sleep -Milliseconds 100 }}; Set-Content '{to}' x\"\n\
             Start-Process -WindowStyle Hidden powershell -ArgumentList '-NoProfile','-Command',$c\nexit 0\n"
        ),
        format!(
            "( i=0; while [ ! -e '{when}' ] && [ $i -lt 300 ]; do sleep 0.1; i=$((i+1)); done; echo alive; echo x > '{to}' ) 2>/dev/null &\nexit 0\n"
        ),
    );
    home.registers(&waits, Event::Start, &["claude-code"], 30);
    home.goes_over();
    assert_eq!(home.told("claude-code", "{}"), nothing());
    std::fs::write(&asked, "").unwrap();
    let began = Instant::now();
    while !at.exists() && began.elapsed() < Duration::from_secs(30) {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(at.exists());
}

fn spelled(at: &Path) -> String {
    at.to_string_lossy().replace('\\', "/")
}
