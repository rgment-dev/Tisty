use std::path::PathBuf;

use serde_json::{Value, json};
use tisty_core::api::syncing::agents::hook_run;
use tisty_plugin::calls::files::PlaceKind;
use tisty_plugin::placed::Placed;

use super::*;
use crate::plugin_bridge::process::{going::Runs, look};
use crate::plugin_sends::{Leaves, To, What};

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
        placed(process::asked(args)?, &self.who, &self.paths.private())
    }

    fn runs(&self, asked: Asked) -> Result<Ran, Refused> {
        let runs = Runs::default();
        let shown = process::Shown {
            runs: &runs,
            tell: &|_| (),
        };
        run(&self.who, asked, &self.paths, shown, &|| false)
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
    let shown = json(&look(&lab.who, asked.clone()).unwrap());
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
        json(&look(&lab.who, asked.clone()).unwrap())["secretInInput"],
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
    let private = lab.paths.private();
    for (field, more) in [
        ("input", json!({ "input": "a" })),
        ("output", json!({ "output": true })),
        ("place", json!({ "place": "archive" })),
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
        json(&look(&lab.who, asked).unwrap())["print"].clone()
    };
    let all = [
        json!({}),
        json!({ "input": "a" }),
        json!({ "input": "b" }),
        json!({ "output": true }),
        json!({ "place": "archive" }),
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
    let more = json!({ "input": "milk\n", "output": true, "place": "archive" });
    let asked = lab.asks(&asking("cat", "exit", &more)).unwrap();
    let ticket = json(&look(&lab.who, asked).unwrap())["ticket"].clone();

    let leaving = process::leaving(&lab.who.id, ticket.as_str().unwrap())
        .unwrap()
        .leaving();

    let To::Script { works, .. } = &leaving.to else {
        panic!("{:?}", leaving.to)
    };
    assert_eq!(works.at.as_deref(), Some(&*archive.to_string_lossy()));
    assert!(works.output);
    let input = leaving.items.iter().find(|one| one.what == What::Input);
    assert_eq!(&*input.unwrap().bytes, b"milk\n");
}
