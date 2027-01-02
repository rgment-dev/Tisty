use std::path::PathBuf;

use serde_json::{Value, json};
use tisty_core::api::syncing::agents::hook_run;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::files::PlaceKind;
use tisty_plugin::placed::Placed;
use tisty_plugin::record::Installed;

use super::*;
use crate::plugins::asking::run_once::look;
use crate::plugins::asking::sends::{Leaves, To, What};
use crate::plugins::door::pass::let_in;
use crate::plugins::kept::runs::Runs;

const KEY: &str = "ghp_1234567890abcdefghijklmnopqrstuvwx";

// Each test names its own plugin: the scripts that wait are shared.
fn plugin(id: &str, api: &str) -> Installed {
    let held = json!([{ "id": "processes.run", "required": false, "reach": "everything" }]);
    let record = json!({
        "id": id, "name": "Kanban", "version": "1.0.0", "api": api,
        "print": "abc", "provenance": "reviewed", "declared": held, "granted": held,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

fn pick<'a>(posix: &'a str, windows: &'a str) -> (&'static str, &'a str) {
    match hook_run::interpreter("sh").is_ok() {
        true => ("s.sh", posix),
        false => ("s.ps1", windows),
    }
}

struct Lab {
    home: tempfile::TempDir,
    paths: Paths,
    who: Installed,
}

impl Lab {
    fn new(id: &str) -> Self {
        let home = tempfile::tempdir().unwrap();
        let paths = Paths::new(home.path().join("data"), home.path().join("config"));
        let who = plugin(id, "1.1.0");
        Self { home, paths, who }
    }

    fn folder(&self, name: &str) -> PathBuf {
        let at = self.home.path().join(name);
        std::fs::create_dir_all(&at).unwrap();
        at
    }

    fn gives(&self, given: &[(&str, &Path)]) {
        let all: Vec<Placed> = given
            .iter()
            .map(|(id, at)| Placed {
                id: (*id).to_owned(),
                title: "Archive".to_owned(),
                kind: PlaceKind::Folder,
                uses: Vec::new(),
                at: (*at).to_owned(),
                real: at.canonicalize().unwrap(),
                suggested: None,
                distro: None,
                endings: Vec::new(),
            })
            .collect();
        let at = self.paths.private().join("addon-places");
        std::fs::create_dir_all(&at).unwrap();
        let said = serde_json::to_vec(&all).unwrap();
        std::fs::write(at.join(format!("{}.json", self.who.id)), said).unwrap();
    }

    fn asks(&self, args: &Value) -> Result<Asked, Fault> {
        let pass = let_in(self.who.clone(), Method::ProcessesRun)?;
        placed(process::asked(args)?, &pass, &self.paths.private())
    }

    fn runs(&self, asked: Asked) -> Result<Ran, Refused> {
        let runs = Runs::default();
        let shown = process::Shown {
            runs: &runs,
            tell: &|_| (),
        };
        let pass = let_in(self.who.clone(), Method::ProcessesRun)?;
        run(&pass, asked, &self.paths, shown, &|| false)
    }

    fn told(&self, args: &Value) -> Value {
        json(&self.runs(self.asks(args).unwrap()).unwrap())
    }
}

fn json<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap()
}

fn asking(posix: &str, windows: &str, more: &Value) -> Value {
    let (name, script) = pick(posix, windows);
    let mut args = json!({ "name": name, "script": script });
    let more = more.as_object().unwrap().clone();
    args.as_object_mut().unwrap().extend(more);
    args
}

#[test]
fn a_script_reads_what_it_is_sent_and_its_words_come_back_only_when_asked_for() {
    let lab = Lab::new("sent-and-told");
    let (posix, windows) = ("cat", "[Console]::Out.Write([Console]::In.ReadToEnd())");
    let sent = "milk\nbread\n";

    let told = lab.told(&asking(
        posix,
        windows,
        &json!({ "input": sent, "output": true }),
    ));
    assert_eq!(
        (&told["code"], &told["output"], &told["veiled"]),
        (&json!(0), &json!({ "text": sent, "cut": false }), &json!(0))
    );

    let told = lab.told(&asking(posix, windows, &json!({ "input": sent })));
    assert_eq!((&told["code"], &told["output"]), (&json!(0), &Value::Null));
}

#[test]
fn a_script_works_in_the_folder_the_person_gave_and_leaves_nothing_of_tistys_there() {
    let lab = Lab::new("works-in-a-folder");
    let archive = lab.folder("archive");
    lab.gives(&[("archive", &archive)]);
    let args = asking(
        "printf hi > here.txt",
        "[IO.File]::WriteAllText((Join-Path (Get-Location) 'here.txt'), 'hi')",
        &json!({ "place": "archive" }),
    );

    let asked = lab.asks(&args).unwrap();
    let shown = json(&look(&lab.who.id, asked.clone()).unwrap());
    assert_eq!(shown["at"], json!(archive.to_string_lossy()));
    assert_eq!(json(&lab.runs(asked).unwrap())["code"], 0);

    let left: Vec<_> = std::fs::read_dir(&archive).unwrap().flatten().collect();
    assert_eq!(left.len(), 1);
    assert_eq!(std::fs::read(left[0].path()).unwrap(), b"hi");
}

#[test]
fn it_does_not_run_in_a_folder_taken_back_or_changed_while_the_person_was_asked() {
    let lab = Lab::new("taken-meanwhile");
    let (archive, other) = (lab.folder("archive"), lab.folder("other"));
    let args = asking("exit 0", "exit 0", &json!({ "place": "archive" }));
    lab.gives(&[]);
    assert_eq!(lab.asks(&args).unwrap_err(), Refused::Missing);

    for now in [vec![], vec![("archive", &*other)]] {
        lab.gives(&[("archive", &archive)]);
        let asked = lab.asks(&args).unwrap();
        lab.gives(&now);
        assert_eq!(lab.runs(asked).unwrap_err(), Refused::Changed);
    }
}

#[test]
fn taking_the_folder_back_ends_what_runs_there() {
    let lab = Lab::new("taken-while-it-runs");
    let archive = lab.folder("archive");
    lab.gives(&[("archive", &archive)]);
    let args = asking(
        "echo ran > began\nsleep 60",
        "Set-Content began ran\nStart-Sleep -Seconds 60",
        &json!({ "place": "archive" }),
    );
    let asked = lab.asks(&args).unwrap();
    let began = Instant::now();

    let ran = std::thread::scope(|all| {
        let running = all.spawn(|| lab.runs(asked));
        while !archive.join("began").exists() && !running.is_finished() {
            std::thread::sleep(Duration::from_millis(20));
        }
        lab.gives(&[]);
        running.join().unwrap()
    });

    assert_eq!(ran.unwrap_err(), Refused::Cancelled);
    assert!(began.elapsed() < Duration::from_secs(50));
}

#[test]
fn a_key_in_what_it_is_sent_is_told_to_the_person_and_one_it_writes_comes_covered() {
    let lab = Lab::new("keys-both-ways");
    let sent = format!("one\ntoken={KEY}\ntwo\n");
    let args = asking(
        "cat; printf 'token=%s%s\\n' ghp_ 1234567890abcdefghijklmnopqrstuvwx >&2",
        "[Console]::Out.Write([Console]::In.ReadToEnd()); [Console]::Error.WriteLine('token=ghp_' + '1234567890abcdefghijklmnopqrstuvwx')",
        &json!({ "input": sent, "output": true }),
    );
    let asked = lab.asks(&args).unwrap();

    assert_eq!(
        json(&look(&lab.who.id, asked.clone()).unwrap())["secretInInput"],
        true
    );
    let told = json(&lab.runs(asked).unwrap());

    assert!(!told.to_string().contains(KEY), "{told}");
    assert_eq!(told["veiled"], 2);
    let said = told["output"]["text"].as_str().unwrap();
    assert!(
        said.starts_with("one\n") && said.ends_with("two\n"),
        "{said}"
    );
}

#[test]
fn a_cut_answer_says_so_and_never_ends_in_half_a_word() {
    let more = Output {
        bytes: format!("first second {}", &KEY[..20]).into_bytes(),
        more: true,
    };
    let ran = processes::Ran {
        code: Some(0),
        said: String::new(),
        said_more: false,
        timed_out: false,
        took: std::time::Duration::ZERO,
    };

    let told = json(&ended(ran, Some(more)));

    assert_eq!(
        told["output"],
        json!({ "text": "first second", "cut": true })
    );
}

#[test]
fn what_it_is_sent_has_a_limit_and_one_made_for_1_0_asks_for_none_of_this() {
    let lab = Lab::new("limits-of-a-run");
    let long = |size: usize| json!({ "input": "a".repeat(size) });
    assert!(lab.asks(&asking("cat", "exit", &long(RUN_CARRIES))).is_ok());
    assert_eq!(
        lab.asks(&asking("cat", "exit", &long(RUN_CARRIES + 1)))
            .unwrap_err(),
        Refused::TooBig
    );

    let old = plugin("limits-of-a-run-old", "1.0.0");
    let old = let_in(old, Method::ProcessesRun).unwrap();
    let private = lab.paths.private();
    for (field, more) in [
        ("input", json!({ "input": "a" })),
        ("output", json!({ "output": true })),
        ("place", json!({ "place": "archive" })),
        ("vars", json!({ "vars": { "TISTY_HOOK_EVENT": "Stop" } })),
        ("vars", json!({ "vars": {} })),
    ] {
        let asked = process::asked(&asking("cat", "exit", &more)).unwrap();
        assert_eq!(
            placed(asked, &old, &private).unwrap_err(),
            Fault::invalid(field)
        );
    }
    let plain = process::asked(&asking("cat", "exit", &json!({}))).unwrap();
    assert!(placed(plain, &old, &private).is_ok());
}

#[test]
fn another_input_folder_or_answer_is_another_question() {
    let lab = Lab::new("another-question");
    let archive = lab.folder("archive");
    lab.gives(&[("archive", &archive)]);
    let print = |more: Value| {
        let asked = lab.asks(&asking("cat", "exit", &more)).unwrap();
        json(&look(&lab.who.id, asked).unwrap())["print"].clone()
    };
    let all = [
        json!({}),
        json!({ "input": "a" }),
        json!({ "input": "b" }),
        json!({ "output": true }),
        json!({ "place": "archive" }),
        json!({ "vars": { "TISTY_HOOK_EVENT": "Stop" } }),
        json!({ "vars": { "TISTY_HOOK_EVENT": "Start" } }),
        json!({ "vars": { "TISTY_HOOK_AGENT": "Stop" } }),
    ];
    let prints: std::collections::BTreeSet<String> = all
        .iter()
        .map(|one| print(one.clone()).to_string())
        .collect();
    assert_eq!(prints.len(), all.len());
    assert_eq!(print(all[1].clone()), print(all[1].clone()));
}

#[test]
fn one_that_talked_shows_all_it_would_run_with_before_it_leaves() {
    let lab = Lab::new("shown-as-it-leaves");
    let archive = lab.folder("archive");
    lab.gives(&[("archive", &archive)]);
    let vars = json!({ "TISTY_HOOK_EVENT": "Stop" });
    let more = json!({ "input": "milk\n", "output": true, "place": "archive", "vars": vars });
    let asked = lab.asks(&asking("cat", "exit", &more)).unwrap();
    let ticket = json(&look(&lab.who.id, asked).unwrap())["ticket"].clone();

    let leaving = process::leaving(&lab.who.id, ticket.as_str().unwrap())
        .unwrap()
        .leaving();

    assert_eq!(json(&leaving.to)["vars"], vars);
    let To::Script { works, .. } = &leaving.to else {
        panic!("{:?}", leaving.to)
    };
    assert_eq!(works.at.as_deref(), Some(&*archive.to_string_lossy()));
    assert!(works.output);
    let input = leaving.items.iter().find(|one| one.what == What::Input);
    assert_eq!(&*input.unwrap().bytes, b"milk\n");
}

fn refused(lab: &Lab, vars: &Value) -> Option<Fault> {
    let args = asking("exit 0", "exit 0", &json!({ "vars": vars }));
    lab.asks(&args).err()
}

#[test]
fn a_script_gets_the_values_it_is_given_and_the_person_sees_each() {
    let lab = Lab::new("given-values");
    let vars =
        json!({ "TISTY_HOOK_EVENT": "$(exit 3) `a` \"b\" %PATH%", "TISTY_HOOK_AGENT": "codex" });
    let args = |more: &Value| {
        asking(
            "[ -n \"$TISTY_HOOK_EVENT\" ] || exit 4; printf '%s|%s|%s' \"$TISTY_HOOK_EVENT\" \"$TISTY_HOOK_AGENT\" \"$TISTY_PLUGIN\"",
            "if (-not $env:TISTY_HOOK_EVENT) { exit 4 }; [Console]::Out.Write($env:TISTY_HOOK_EVENT + '|' + $env:TISTY_HOOK_AGENT + '|' + $env:TISTY_PLUGIN)",
            more,
        )
    };

    let asked = lab
        .asks(&args(&json!({ "vars": vars, "output": true })))
        .unwrap();
    assert_eq!(
        json(&look(&lab.who.id, asked.clone()).unwrap())["vars"],
        vars
    );
    let told = json(&lab.runs(asked).unwrap());
    assert_eq!(
        told["output"]["text"],
        "$(exit 3) `a` \"b\" %PATH%|codex|given-values"
    );

    assert_eq!(lab.told(&args(&json!({ "vars": vars })))["code"], 0);
    assert_eq!(lab.told(&args(&json!({ "vars": {} })))["code"], 4);
    let without = look(&lab.who.id, lab.asks(&args(&json!({}))).unwrap()).unwrap();
    assert!(json(&without).get("vars").is_none());
}

#[test]
fn a_value_has_a_name_of_tistys_that_no_program_of_its_own_reads() {
    let lab = Lab::new("names-of-values");
    let named = |name: &str| refused(&lab, &json!({ name: "x" }));
    let longest = format!("TISTY_{}", "A".repeat(58));
    for name in ["TISTY_HOOK_EVENT", "TISTY_2_A", longest.as_str()] {
        assert_eq!(named(name), None, "{name}");
    }
    let longer = format!("{longest}A");
    for name in [
        "PATH",
        "NODE_OPTIONS",
        "LD_PRELOAD",
        "PYTHONPATH",
        "APP_EVENT",
        "TISTY",
        "TISTY_",
        "tisty_hook_event",
        "TISTY_Hook",
        "TISTY_A=B",
        "TISTY_A-B",
        "TISTY_Ñ",
        " TISTY_A",
        "TISTY_DATA",
        "TISTY_PLUGIN",
        "TISTY_SCRIPTS",
        longer.as_str(),
    ] {
        assert_eq!(named(name), Some(Fault::invalid("vars")), "{name}");
    }
}

#[test]
fn a_value_is_a_short_text_on_one_line_seen_whole() {
    let lab = Lab::new("text-of-values");
    let said = |said: &str| refused(&lab, &json!({ "TISTY_A": said }));
    for one in ["x", "ñandú  y más", &*"ñ".repeat(500)] {
        assert_eq!(said(one), None, "{one}");
    }
    for one in [
        "",
        " ",
        " x",
        "x\u{a0}",
        "a\nb",
        "a\rb",
        "a\tb",
        "a\0b",
        "a\u{85}b",
        "a\u{2028}b",
        "a\u{2029}b",
        &*"x".repeat(501),
    ] {
        assert_eq!(said(one), Some(Fault::invalid("vars")), "{one:?}");
    }
}

#[test]
fn it_is_given_ten_values_at_most() {
    let lab = Lab::new("many-values");
    let many = |many: usize| {
        let all = (0..many).map(|at| (format!("TISTY_A{at}"), json!("x")));
        refused(&lab, &Value::Object(all.collect()))
    };
    assert_eq!(many(10), None);
    assert_eq!(many(11), Some(Fault::invalid("vars")));
}

#[test]
fn a_value_with_a_key_is_refused_as_the_script_is() {
    let lab = Lab::new("keys-in-values");
    let script = pick("exit 0", "exit 0").0;
    let held = json!({ "name": script, "script": format!("echo {KEY}") });
    let as_the_script = lab.asks(&held).unwrap_err();
    for said in [KEY.to_owned(), format!("the {KEY} one")] {
        assert_eq!(
            refused(&lab, &json!({ "TISTY_A": said })),
            Some(as_the_script.clone())
        );
    }

    let short = json!({ "TISTY_DB_PASSWORD": "Abcd12345678", "TISTY_API_TOKEN": "Xyz987654321" });
    assert_eq!(refused(&lab, &short), Some(as_the_script));
}
