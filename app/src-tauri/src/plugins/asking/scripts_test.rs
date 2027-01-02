use serde_json::{Value, json};
use tisty_core::api::mcp::agent::secret_in;
use tisty_core::api::programs::scripts::manner;
use tisty_core::api::syncing::agents::hook_run;
use tisty_plugin::calls::read;
use tisty_plugin::calls::scripts::{self as told, ScriptState};
use tisty_plugin::placed::{Placed, Places};

use super::*;
use crate::plugins::calls::scripts::cards;
use crate::plugins::door::pass::testing::pass;
use crate::plugins::kept::placed::standing::{Linux, on_this_computer};
use crate::plugins::kept::scripts::{WSL, plain};
use crate::plugins::running::scripts::{Seen, pause, seen};
use crate::wiring::places::Registered;

const ID: &str = "kanban-board";

fn record(granted: &[&str]) -> Installed {
    let held: Vec<Value> = granted
        .iter()
        .map(|id| json!({ "id": id, "required": false, "reach": "everything" }))
        .collect();
    let record = json!({
        "id": ID, "name": "Kanban", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "reviewed", "declared": held, "granted": held,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

fn asked_by() -> Pass {
    pass(&record(&[KEEP]), "processes.keep")
}

fn nowhere(_: &str) -> Result<(Place, Option<Distro>), Refused> {
    Err(Refused::Missing)
}

fn unhung(_: &Thing) -> Result<(event::Thing, String), Fault> {
    Err(Refused::Missing.into())
}

fn unfiled(_: &Thing) -> Result<(String, String), Fault> {
    Err(Refused::Missing.into())
}

fn untold(_: &event::Thing) -> Option<Thing> {
    None
}

fn near() -> Near<'static> {
    Near {
        placed: &nowhere,
        hung: &unhung,
        filed: &unfiled,
    }
}

fn taken_of(args: Value) -> Result<Vec<Taken>, Fault> {
    wanted(ID, read(&args)?, &near())
}

fn why(args: Value) -> Fault {
    taken_of(args).unwrap_err()
}

// What this computer surely runs, since nothing here is started.
fn named(leaf: &str) -> String {
    let ending = ["ps1", "sh"]
        .into_iter()
        .find(|one| hook_run::interpreter(one).is_ok())
        .expect("no shell here");
    format!("{leaf}.{ending}")
}

fn asks(home: &Path, args: Value) -> (Question, Sheet) {
    question(home, &asked_by(), "main", taken_of(args).unwrap()).unwrap()
}

// What the person gives is kept apart from what they approve.
fn homes(home: &Path) -> (PathBuf, PathBuf) {
    (home.to_owned(), home.join("private"))
}

fn agrees(home: &Path, question: &Question) -> Answer<Vec<ScriptCalls>> {
    asking().insert(ID.to_owned(), question.clone());
    let said = agreed(
        &homes(home),
        Some(record(&[KEEP])),
        (ID, &question.ticket, "main"),
    );
    asking().remove(ID);
    said
}

// The question of a plugin is one for the whole process, so the tests that ask go one at a time.
static ONE: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

#[test]
fn what_the_contract_promises_is_what_the_core_takes() {
    assert_eq!(told::MOST_LINES, manner::LINES_AT_MOST);
    assert_eq!(told::MOST_ANSWERS, manner::TABLES_AT_MOST);
    assert_eq!(told::MOST_ROWS, manner::ROWS_AT_MOST);
    assert_eq!(told::MOST_CONDITIONS, manner::CONDITIONS_AT_MOST);
    assert_eq!(told::MOST_VARS, manner::VARS_AT_MOST);
    assert_eq!(told::LONGEST_SAID, manner::TEXT_AT_MOST);
    assert_eq!(told::LONGEST_NAMED, manner::NAME_AT_MOST);
    assert_eq!(told::MOST_SECONDS, scripts::LONGEST_SECONDS as usize);
    const { assert!(SCRIPTS_AT_MOST <= scripts::SCRIPT_AT_MOST) };
}

#[test]
fn all_that_is_asked_for_reaches_what_the_yes_keeps() {
    let args = json!({ "scripts": [{
        "name": "check.py", "script": "import check", "where": "caller", "seconds": 90, "keeps": ["PYTHONPATH"],
        "lines": [{ "line": "editor", "vars": { "STYLE": "short" }, "answers": [
            { "when": [{ "field": "stop", "there": true }, { "var": "HOLIDAY", "there": false }] },
            { "rows": [
                { "on": 3, "output": { "text": "{{errors}}", "silent": "none" }, "errors": { "text": "" }, "code": 0,
                  "repeat": { "times": "not-twice", "by": ["session"], "told": "again" } },
                { "on": "late" }, { "on": "not-run" }, { "on": "any-other" },
            ] },
        ] }],
    }] });

    let one = taken_of(args).unwrap().remove(0).one;

    assert_eq!((one.seconds, one.manner.where_called), (90, true));
    assert_eq!(one.manner.keeps.iter().collect::<Vec<_>>(), ["PYTHONPATH"]);
    let line = &one.manner.lines[0];
    assert_eq!(
        (line.name.as_str(), line.vars["STYLE"].as_str()),
        ("editor", "short")
    );
    let field = When {
        of: Of::Field("stop".into()),
        there: true,
    };
    assert_eq!(line.answers[0].when[0], field);
    assert_eq!(line.answers[0].when[1].of, Of::Var("HOLIDAY".into()));
    assert_eq!(line.answers[0].rows, None);
    let rows = line.answers[1].rows.as_ref().unwrap();
    let first = Row {
        on: On::Code(3),
        output: Says::Text {
            text: "{{errors}}".into(),
            silent: "none".into(),
            trim: false,
        },
        errors: Says::Nothing,
        code: Some(0),
        repeat: Some(Repeat {
            times: Times::NotTwice,
            by: vec!["session".into()],
            told: Some("again".into()),
        }),
        stops: false,
    };
    assert_eq!(rows[0], first);
    let ends: Vec<On> = rows.iter().map(|one| one.on).collect();
    assert_eq!(ends[1..], [On::Late, On::NotRun, On::AnyOther]);
    assert_eq!(
        (&rows[1].output, &rows[1].errors),
        (&Says::AsIs, &Says::AsIs)
    );
}

#[test]
fn what_could_not_be_kept_or_shown_is_refused_before_anybody_is_asked() {
    let one = |more: Value| {
        let mut script = json!({ "name": "s.sh", "script": "true" });
        script
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        json!({ "scripts": [script] })
    };
    let at = |more: Value| why(one(more)).data.unwrap()["field"].clone();
    assert_eq!(at(json!({ "name": "s.exe" })), "name");
    assert_eq!(at(json!({ "script": "  " })), "script");
    assert_eq!(at(json!({ "keeps": ["PATH"] })), "keeps");
    assert_eq!(at(json!({ "lines": [{ "line": "a b" }] })), "line");
    assert_eq!(
        at(json!({ "lines": [{ "line": "a" }, { "line": "a" }] })),
        "lines"
    );
    for var in ["PATH", "LD_PRELOAD", "NODE_OPTIONS"] {
        assert_eq!(
            at(json!({ "lines": [{ "line": "a", "vars": { var: "x" } }] })),
            "vars"
        );
    }
    let twice = json!([{ "rows": [{ "on": 1 }, { "on": 1 }] }]);
    assert_eq!(
        at(json!({ "lines": [{ "line": "a", "answers": twice }] })),
        "answers"
    );
    assert_eq!(why(one(json!({ "place": "archive" }))), Refused::Missing);
    assert_eq!(
        why(one(json!({ "script": "true # \r rm -rf ." }))),
        Refused::Unfit
    );
    assert_eq!(
        why(one(json!({ "script": "true # \u{2028} rm" }))),
        Refused::Unfit
    );

    let two = json!({ "name": "s.sh", "script": "true" });
    assert!(taken_of(json!({ "scripts": [] })).is_err());
    assert!(taken_of(json!({ "scripts": [two, two] })).is_err());
    let half = "x".repeat(SCRIPTS_AT_MOST / 2 + 1);
    let long = |name: &str| json!({ "name": name, "script": half });
    let both = json!({ "scripts": [long("a.sh"), long("b.sh")] });
    assert_eq!(why(both), Refused::TooBig);
}

#[test]
fn a_secret_is_told_to_the_person_and_never_to_the_plugin() {
    let _alone = alone();
    let home = tempfile::tempdir().unwrap();
    let secret = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
    assert!(secret_in(secret.as_bytes()).is_some());
    let script = json!({ "scripts": [{ "name": named("s"), "script": secret }] });
    let line = json!({ "line": "a", "vars": { "KEY": secret } });
    let of = |line: Value| json!({ "scripts": [{ "name": named("s"), "script": "true", "lines": [line] }] });
    let rows = |row: Value| of(json!({ "line": "a", "answers": [{ "rows": [row] }] }));
    let output = rows(json!({ "on": 1, "output": { "text": secret } }));
    let errors = rows(json!({ "on": 1, "errors": { "text": "x", "silent": secret } }));
    let when =
        of(json!({ "line": "a", "answers": [{ "when": [{ "field": secret, "there": true }] }] }));
    let round =
        rows(json!({ "on": 1, "repeat": { "times": "once", "by": ["x"], "told": secret } }));
    let told = |args: Value| {
        let (question, sheet) = asks(home.path(), args);
        let one = &sheet.scripts[0];
        let kept = json!(agrees(home.path(), &question).unwrap()).to_string();
        assert!(!kept.contains("ecret") && !kept.contains(&secret));
        (one.secret, one.secret_in_lines)
    };
    assert_eq!(told(script), (true, false));
    for args in [of(line), output, errors, when, round] {
        assert_eq!(told(args), (false, true));
    }
    let list = json!(cards(home.path(), ID, None, &untold).unwrap()).to_string();
    assert!(!list.contains("ecret") && !list.contains(&secret));
}

#[test]
fn a_script_with_the_line_ends_of_windows_is_kept_as_it_is_and_the_person_told() {
    let _alone = alone();
    let home = tempfile::tempdir().unwrap();
    let script = "echo a\r\nexit 0\r\n";
    let args = json!({ "scripts": [{ "name": "s.sh", "script": script }] });
    let taken = taken_of(args).unwrap().remove(0);
    assert_eq!(taken.one.script, script);
    assert!(shown(&taken, false, false).unwrap().changes_line_ends);

    let plain = json!({ "scripts": [{ "name": named("s"), "script": "exit 0\n" }] });
    assert!(!asks(home.path(), plain).1.scripts[0].changes_line_ends);
}

#[test]
fn what_a_script_hangs_from_is_named_to_the_person_and_told_back_to_the_plugin() {
    let _alone = alone();
    let home = tempfile::tempdir().unwrap();
    let id = ulid::Ulid::generate();
    let hung = |of: &Thing| match of {
        Thing::Task { .. } => Ok((event::Thing::Task(id), "Weekly plan".to_owned())),
        _ => Err(Refused::Missing.into()),
    };
    let near = Near {
        placed: &nowhere,
        hung: &hung,
        filed: &unfiled,
    };
    let asked = |of: Value| {
        let args = json!({ "scripts": [{ "name": named("s"), "script": "exit 0", "of": of }] });
        wanted(ID, read(&args).unwrap(), &near)
    };
    let taken = asked(json!({ "task": id })).unwrap();
    let (asks, sheet) = question(home.path(), &asked_by(), "main", taken).unwrap();
    assert_eq!(sheet.scripts[0].hangs.as_deref(), Some("Weekly plan"));
    agrees(home.path(), &asks).unwrap();
    let told = |of: &event::Thing| {
        assert_eq!(of, &event::Thing::Task(id));
        serde_json::from_value(json!({ "task": id })).ok()
    };
    let cards = cards(home.path(), ID, None, &told).unwrap();
    assert_eq!(json!(cards[0].of), json!({ "task": id }));
    let gone = asked(json!({ "folder": id })).unwrap_err();
    assert_eq!(gone, Refused::Missing);
}

#[test]
fn a_no_to_a_script_of_one_thing_is_no_no_to_that_of_another_of_the_same_name() {
    let home = tempfile::tempdir().unwrap();
    let prints = [ulid::Ulid::generate(), ulid::Ulid::generate()].map(|id| {
        ["Notes", "Notes, renamed"].map(|title| {
            let hung = |_: &Thing| Ok((event::Thing::Task(id), title.to_owned()));
            let near = Near {
                placed: &nowhere,
                hung: &hung,
                filed: &unfiled,
            };
            let of = json!({ "task": id });
            let args = json!({ "scripts": [{ "name": named("s"), "script": "exit 0", "of": of }] });
            let taken = wanted(ID, read(&args).unwrap(), &near).unwrap();
            let (_, sheet) = question(home.path(), &asked_by(), "main", taken).unwrap();
            sheet.print
        })
    });
    assert_eq!(prints[0][0], prints[0][1]);
    assert_ne!(prints[0][0], prints[1][0]);
}

#[test]
fn the_person_sees_as_whom_it_runs_in_a_distribution() {
    let distro = Distro {
        id: "{12345678-1234-1234-1234-123456789abc}".into(),
        name: "Ubuntu".into(),
        user: "root".into(),
    };
    let args = json!({ "scripts": [{ "name": "s.sh", "script": "true" }] });
    let mut taken = taken_of(args).unwrap().remove(0);
    taken.one.distro = Some(distro);
    let said = shown(&taken, false, false).unwrap();
    assert_eq!(said.distro.as_deref(), Some("Ubuntu"));
    assert_eq!(said.user.as_deref(), Some("root"));
}

#[test]
fn one_in_a_distribution_is_allowed_only_with_the_permission_for_those_too() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let args = json!({ "scripts": [
        { "name": "here.sh", "script": "true" },
        { "name": "there.sh", "script": "true" },
    ] });
    let mut wanted: Vec<_> = taken_of(args)
        .unwrap()
        .into_iter()
        .map(|one| one.one)
        .collect();
    wanted[1].distro = Some(Distro {
        id: "12345678-1234-1234-1234-123456789abc".into(),
        name: "Ubuntu".into(),
        user: "ana".into(),
    });
    scripts::approve_all(home, &wanted, jiff::Timestamp::UNIX_EPOCH).unwrap();
    let allowed = |granted: &[&str]| -> Vec<Value> {
        let at = home.join(tisty_plugin::record::RECORDS);
        std::fs::create_dir_all(&at).unwrap();
        let record = serde_json::to_vec(&record(granted)).unwrap();
        std::fs::write(at.join(format!("{ID}.json")), record).unwrap();
        let all = seen(home, ID).into_iter();
        all.map(|one| json!(one)["allowed"].clone()).collect()
    };
    assert_eq!(allowed(&[WSL]), [false, false]);
    assert_eq!(allowed(&[KEEP]), [true, false]);
    let there = tisty_plugin::runs::Here::now().means(WSL);
    assert_eq!(allowed(&[KEEP, WSL]), [true, there]);
}

#[test]
fn what_the_plugin_says_of_its_use_is_shown_as_its_own_and_asks_nothing_by_itself() {
    let _alone = alone();
    let home = tempfile::tempdir().unwrap();
    let name = named("s");
    let one =
        |used: &str| json!({ "scripts": [{ "name": name, "script": "exit 0", "used": used }] });
    let (_, first) = asks(home.path(), one("The editor, on saving"));
    let (question, other) = asks(home.path(), one("Something else"));
    let said = |sheet: &Sheet| sheet.scripts[0].used.clone();
    assert_eq!(said(&first).as_deref(), Some("The editor, on saving"));
    assert_eq!(said(&other).as_deref(), Some("Something else"));
    assert_eq!(first.print, other.print);
    agrees(home.path(), &question).unwrap();
    assert!(asks(home.path(), one("And another")).1.whole);
    assert_eq!(why(one(&"x".repeat(201))), Refused::Invalid);
}

#[test]
fn only_what_the_yes_does_not_cover_is_asked_and_it_all_comes_back_in_its_order() {
    let _alone = alone();
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let (first, second) = (named("first"), named("second"));
    let before = json!({ "scripts": [{ "name": second, "script": "exit 0" }] });
    let (question, sheet) = asks(home, before.clone());
    assert_eq!((sheet.whole, sheet.scripts.len()), (false, 1));
    assert!(sheet.items.is_empty() && !sheet.scripts[0].again);
    assert_eq!(scripts::kept(home, ID, &second), Kept::Absent);
    agrees(home, &question).unwrap();

    assert!(asks(home, before).1.whole);
    let both = json!({ "scripts": [
        { "name": first, "script": "exit 0", "lines": [{ "line": "a" }, { "line": "b" }] },
        { "name": second, "script": "exit 0" },
    ] });
    let (question, sheet) = asks(home, both);
    let shown: Vec<&str> = sheet.scripts.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(shown, [first.as_str()]);

    let items = agrees(home, &question).unwrap();
    let keys: Vec<(Option<&str>, &str)> = items
        .iter()
        .flat_map(|one| &one.lines)
        .map(|one| (one.line.as_deref(), one.args[2].as_str()))
        .collect();
    let (a, b, plain) = (
        format!("{ID}:{first}:a"),
        format!("{ID}:{first}:b"),
        format!("{ID}:{second}"),
    );
    assert_eq!(
        keys,
        [
            (Some("a"), a.as_str()),
            (Some("b"), b.as_str()),
            (None, plain.as_str())
        ]
    );

    let changed = json!({ "scripts": [{ "name": second, "script": "exit 1" }] });
    let (_, sheet) = asks(home, changed);
    assert!(sheet.scripts[0].again && !sheet.whole);
}

#[test]
fn a_new_script_of_python_that_names_another_encoding_is_refused_and_one_approved_before_is_not() {
    let _alone = alone();
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let latin = "# coding: latin-1\n";
    let one = |script: &str| json!({ "scripts": [{ "name": "s.py", "script": script }] });
    let asked = |script: &str| question(home, &asked_by(), "main", taken_of(one(script)).unwrap());

    assert_eq!(asked(latin).unwrap_err(), super::why::encoding(1));
    if hook_run::interpreter("py").is_err() {
        return;
    }
    let (question, _) = asked("# coding: utf-8\n").unwrap();
    agrees(home, &question).unwrap();
    assert_eq!(asked(latin).unwrap_err(), super::why::encoding(1));
    approved_before(home, "s.py", latin);

    assert!(asked(latin).unwrap().1.whole);
    pause(home, (ID, "s.py"), true).unwrap();
    assert!(asked(latin).unwrap().1.whole);
}

// As a Tisty that still took any script kept the yes to this one.
fn approved_before(home: &Path, name: &str, script: &str) {
    let Kept::Here(now) = scripts::kept(home, ID, name) else {
        panic!("nothing is kept");
    };
    let folder = home.join("addon-scripts").join(ID);
    let print = tisty_core::api::documents::attach::printed(script.as_bytes());
    let record = folder.join(format!("{name}.json"));
    let said = std::fs::read_to_string(&record).unwrap();
    std::fs::write(&record, said.replace(&now.print, &print)).unwrap();
    std::fs::write(folder.join(format!("{name}.{}", &print[..12])), script).unwrap();
}

#[test]
fn the_permission_approves_no_script_each_is_shown_whole_and_waits_for_a_yes_at_every_change() {
    let _alone = alone();
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let name = named("s");
    let one = |script: &str| json!({ "scripts": [{ "name": name, "script": script }] });
    let kept = || match scripts::kept(home, ID, &name) {
        Kept::Here(approval) => Some(approval.print),
        Kept::Absent => None,
        Kept::Unread => panic!("it does not read"),
    };

    let (question, sheet) = asks(home, one("exit 0"));
    assert_eq!(sheet.scripts[0].script, "exit 0");
    assert_eq!(kept(), None);
    agrees(home, &question).unwrap();
    let first = kept().expect("the yes keeps it");

    let (question, sheet) = asks(home, one("exit 1"));
    assert_eq!(sheet.scripts[0].script, "exit 1");
    assert_eq!(kept().as_ref(), Some(&first));
    agrees(home, &question).unwrap();
    assert_ne!(kept(), Some(first));
}

#[test]
fn one_the_person_paused_says_so_when_it_is_asked_for_again_even_after_its_plugin_dropped_it() {
    let _alone = alone();
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let name = named("s");
    let one = |script: &str| json!({ "scripts": [{ "name": name, "script": script }] });
    let (question, sheet) = asks(home, one("exit 0"));
    assert!(!sheet.scripts[0].paused);
    agrees(home, &question).unwrap();
    pause(home, (ID, &name), true).unwrap();
    assert!(asks(home, one("exit 1")).1.scripts[0].paused);

    assert!(scripts::dropped(home, ID, &name).unwrap());
    let (question, sheet) = asks(home, one("exit 0"));
    assert!(sheet.scripts[0].paused && !sheet.scripts[0].again);
    agrees(home, &question).unwrap();
    assert_eq!(seen(home, ID).remove(0).state, ScriptState::Ready);
    assert!(!asks(home, one("exit 1")).1.scripts[0].paused);
}

#[test]
fn one_the_person_paused_is_asked_for_with_the_same_words_and_only_their_yes_resumes_it() {
    let _alone = alone();
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let (name, other) = (named("s"), named("t"));
    let one = |name: &str| json!({ "name": name, "script": "exit 0" });
    let both = || json!({ "scripts": [one(&name), one(&other)] });
    let (question, _) = asks(home, both());
    agrees(home, &question).unwrap();
    assert!(asks(home, both()).1.whole);

    pause(home, (ID, &name), true).unwrap();
    let (question, sheet) = asks(home, both());
    assert!(!sheet.whole && sheet.resumes && sheet.items.is_empty());
    let told: Vec<_> = sheet
        .scripts
        .iter()
        .map(|one| (&one.name, one.paused))
        .collect();
    assert_eq!(
        told,
        [(&name, true)],
        "nothing is asked of the one that runs"
    );
    assert!(scripts::was_paused(home, ID, &name), "asking lifts nothing");
    let other_words = json!({ "name": name, "script": "exit 1" });
    for more in [
        json!({ "name": named("new"), "script": "exit 0" }),
        other_words,
    ] {
        let beside = json!({ "scripts": [one(&other), more] });
        assert!(!asks(home, beside).1.resumes);
    }
    let mixed = json!({ "scripts": [one(&name), { "name": named("new"), "script": "exit 0" }] });
    assert!(!asks(home, mixed).1.resumes);

    let items = agrees(home, &question).unwrap();
    assert_eq!(items.len(), 2);
    assert!(!scripts::was_paused(home, ID, &name));
    assert!(asks(home, both()).1.whole);
}

#[test]
fn one_a_switch_stopped_is_still_approved_and_nothing_is_asked() {
    let _alone = alone();
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let name = named("s");
    let one = || json!({ "scripts": [{ "name": name, "script": "exit 0" }] });
    let (question, _) = asks(home, one());
    agrees(home, &question).unwrap();
    scripts::off_all(home, ID, true).unwrap();
    let (_, sheet) = asks(home, one());
    assert!(sheet.whole && sheet.scripts.is_empty());
}

#[test]
fn what_runs_it_is_part_of_the_yes_and_one_that_is_gone_asks_again() {
    let _alone = alone();
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let name = named("s");
    let args = json!({ "scripts": [{ "name": name, "script": "exit 0" }] });
    let (mut question, _) = asks(home, args.clone());
    let shown = question.with.clone();
    question.with = vec!["another".to_owned()];
    assert!(agrees(home, &question).is_err());
    assert_eq!(scripts::kept(home, ID, &name), Kept::Absent);
    question.with = shown;
    agrees(home, &question).unwrap();
    assert!(asks(home, args.clone()).1.whole);

    let record = home
        .join("addon-scripts")
        .join(ID)
        .join(format!("{name}.json"));
    let mut kept: Value = serde_json::from_slice(&std::fs::read(&record).unwrap()).unwrap();
    kept["runner"]["program"] = json!(home.join("gone"));
    std::fs::write(&record, kept.to_string()).unwrap();
    assert_eq!(seen(home, ID).remove(0).state, ScriptState::NoProgram);
    let sheet = asks(home, args).1;
    assert!(!sheet.whole && sheet.scripts[0].again);
}

#[test]
fn a_yes_counts_only_for_that_question_of_that_window_while_the_plugin_may() {
    let _alone = alone();
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let name = named("s");
    let (question, _) = asks(
        home,
        json!({ "scripts": [{ "name": name, "script": "exit 0" }] }),
    );
    let ticket = question.ticket.clone();
    asking().insert(ID.to_owned(), question);
    let says = |now: Option<Installed>, ticket: &str, window: &str| {
        agreed(&homes(home), now, (ID, ticket, window)).is_ok()
    };
    let mut other = record(&[KEEP]);
    other.print = "changed".to_owned();

    assert!(!says(Some(record(&[KEEP])), "another", "main"));
    assert!(!says(Some(record(&[KEEP])), &ticket, "plugin-1"));
    assert!(!says(Some(record(&[])), &ticket, "main"));
    assert!(!says(Some(other), &ticket, "main"));
    assert!(!says(None, &ticket, "main"));
    assert_eq!(scripts::kept(home, ID, &name), Kept::Absent);

    assert!(says(Some(record(&[KEEP])), &ticket, "main"));
    assert!(
        !says(Some(record(&[KEEP])), &ticket, "main"),
        "it was answered already"
    );
}

#[test]
fn the_list_says_how_each_stands_and_one_that_is_not_there_is_missing() {
    let _alone = alone();
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let (one, two) = (named("one"), named("two"));
    let both = json!({ "scripts": [
        { "name": one, "script": "exit 0", "where": "caller" },
        { "name": two, "script": "exit 0", "seconds": 5 },
    ] });
    agrees(home, &asks(home, both).0).unwrap();
    scripts::set_rest(home, ID, &two, Some(scripts::Rest::Paused)).unwrap();

    let all = cards(home, ID, None, &untold).unwrap();
    let told: Vec<_> = all
        .iter()
        .map(|one| (one.works, one.seconds, one.state))
        .collect();
    let caller = (Some(ScriptWhere::Caller), Some(60), ScriptState::Ready);
    let paused = (Some(ScriptWhere::Place), Some(5), ScriptState::Paused);
    assert_eq!(told, [caller, paused]);
    assert_eq!(cards(home, ID, Some(&one), &untold).unwrap().len(), 1);
    assert_eq!(
        cards(home, ID, Some("none.sh"), &untold),
        Err(Refused::Missing)
    );
    assert!(cards(home, "another", None, &untold).unwrap().is_empty());
}

#[test]
fn settings_pauses_and_lets_go_on_what_runs_and_nothing_whose_folder_was_taken_back() {
    let _alone = alone();
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let name = named("one");
    let args = json!({ "scripts": [{ "name": name, "script": "exit 0" }] });
    agrees(home, &asks(home, args).0).unwrap();
    let state = || seen(home, ID).remove(0).state;
    assert_eq!(state(), ScriptState::Ready);

    pause(home, (ID, &name), true).unwrap();
    assert_eq!(state(), ScriptState::Paused);
    pause(home, (ID, &name), false).unwrap();
    assert_eq!(state(), ScriptState::Ready);

    scripts::set_rest(home, ID, &name, Some(scripts::Rest::PlaceTaken)).unwrap();
    for paused in [true, false] {
        assert!(pause(home, (ID, &name), paused).is_err());
    }
    assert_eq!(state(), ScriptState::PlaceMissing);
    assert!(pause(home, (ID, "none.sh"), true).is_err());
}

fn placed(id: &str, at: &Path) -> Placed {
    Placed {
        id: id.to_owned(),
        title: "Archive".to_owned(),
        kind: PlaceKind::Folder,
        uses: Vec::new(),
        at: at.to_owned(),
        real: at.canonicalize().unwrap(),
        suggested: None,
        distro: None,
        endings: Vec::new(),
    }
}

struct Lab {
    home: tempfile::TempDir,
    archive: PathBuf,
}

impl Lab {
    fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let archive = home.path().join("archive");
        std::fs::create_dir(&archive).unwrap();
        Self { home, archive }
    }

    fn homes(&self) -> (PathBuf, PathBuf) {
        homes(self.home.path())
    }

    fn gives(&self, all: &[Placed]) {
        let at = self.homes().1.join("addon-places");
        std::fs::create_dir_all(&at).unwrap();
        let said = serde_json::to_vec(all).unwrap();
        std::fs::write(at.join(format!("{ID}.json")), said).unwrap();
    }

    fn given_to(&self, pass: &Pass, id: &str) -> Result<(Place, Option<Distro>), Refused> {
        let stopped = Registered {
            name: "Quiet".to_owned(),
            uid: 1000,
            id: "{quiet}".to_owned(),
        };
        let linux = Linux {
            registered: &|| vec![stopped.clone()],
            running: &Vec::new,
            inside: &|_| panic!("it would start it"),
        };
        let own = |at: &Path| at.ends_with("tisty");
        let here = Here::with(self.home.path().to_owned(), &|_| None, &own, linux);
        given(&self.homes().1, ID, &|| pass.needs(WSL), &here, id)
    }

    fn given(&self, id: &str) -> Result<(Place, Option<Distro>), Refused> {
        self.given_to(&asked_by(), id)
    }

    fn asks(&self) -> (Question, Sheet) {
        let near = Near {
            placed: &|id| self.given(id),
            hung: &unhung,
            filed: &unfiled,
        };
        let one = json!({ "name": named("s"), "script": "exit 0", "place": "archive" });
        let taken = wanted(ID, read(&json!({ "scripts": [one] })).unwrap(), &near).unwrap();
        question(self.home.path(), &asked_by(), "main", taken).unwrap()
    }

    fn stands(&self) -> Seen {
        seen(self.home.path(), ID).pop().unwrap()
    }
}

#[test]
fn a_script_works_only_in_a_folder_the_person_gave_and_that_is_there_now() {
    let lab = Lab::new();
    assert_eq!(lab.given("archive").unwrap_err(), Refused::Missing);
    let file = lab.home.path().join("one.txt");
    std::fs::write(&file, "").unwrap();
    let own = lab.home.path().join("tisty");
    std::fs::create_dir(&own).unwrap();
    let away = lab.home.path().join("away");
    std::fs::create_dir(&away).unwrap();
    let far = Placed {
        distro: Some(tisty_plugin::placed::Distro {
            name: "Quiet".to_owned(),
            id: "{quiet}".to_owned(),
        }),
        ..placed("far", &lab.archive)
    };
    lab.gives(&[
        placed("archive", &lab.archive),
        placed("own", &own),
        placed("away", &away),
        Placed {
            real: away.canonicalize().unwrap(),
            ..placed("elsewhere", &lab.archive)
        },
        Placed {
            kind: PlaceKind::Files,
            ..placed("file", &file)
        },
        far,
    ]);
    std::fs::remove_dir(&away).unwrap();

    let (place, distro) = lab.given("archive").unwrap();
    assert_eq!((place.at, distro), (lab.archive.clone(), None));
    for (id, why) in [
        ("other", Refused::Missing),
        ("away", Refused::Missing),
        ("own", Refused::Changed),
        ("elsewhere", Refused::Changed),
        ("file", Refused::Unfit),
    ] {
        assert_eq!(lab.given(id).unwrap_err(), why, "{id}");
    }
    assert_eq!(lab.given("far").unwrap_err().word(), "denied");
    // Only where Linux runs inside is there a leave to use it.
    let both = record(&[KEEP, WSL]);
    if holds(&both, WSL) {
        let approved = Approved::default();
        assert!(approved.open(record(&[KEEP])));
        let near = pass(&both, "processes.keep");
        lab.given_to(&near, "archive").unwrap();
        assert!(near.stands(&approved));

        let far = pass(&both, "processes.keep");
        let stopped = lab.given_to(&far, "far");
        assert_eq!(stopped.unwrap_err(), Refused::NotRunning);
        assert!(!far.stands(&approved));
    }
}

#[test]
fn a_script_stops_once_its_folder_is_taken_back_and_runs_again_only_with_a_new_yes() {
    let _alone = alone();
    let lab = Lab::new();
    let (home, private) = lab.homes();
    let gives = || lab.gives(&[placed("archive", &lab.archive)]);
    gives();
    let (question, sheet) = lab.asks();
    assert_eq!(sheet.scripts[0].at.as_deref(), Some(&*plain(&lab.archive)));
    agrees(&home, &question).unwrap();
    left_without(&home, &private, ID).unwrap();
    assert_eq!(
        (lab.stands().state, lab.stands().taken),
        (ScriptState::Ready, false)
    );
    assert!(lab.asks().1.whole);

    let elsewhere = home.join("other");
    std::fs::create_dir(&elsewhere).unwrap();
    for now in [vec![], vec![placed("archive", &elsewhere)]] {
        lab.gives(&now);
        left_without(&home, &private, ID).unwrap();
        assert_eq!(
            (lab.stands().state, lab.stands().taken),
            (ScriptState::PlaceMissing, true)
        );
        gives();
        left_without(&home, &private, ID).unwrap();
        assert!(lab.stands().taken);
        let (question, sheet) = lab.asks();
        assert!(!sheet.whole);
        agrees(&home, &question).unwrap();
        assert!(!lab.stands().taken);
    }

    // What cannot be read now is not a no.
    let at = private.join("addon-places").join(format!("{ID}.json"));
    std::fs::write(at, "not json").unwrap();
    left_without(&home, &private, ID).unwrap();
    assert!(!lab.stands().taken);
}

#[test]
fn a_folder_of_a_distro_is_the_one_given_however_each_writes_its_id_and_its_way() {
    let home = tempfile::tempdir().unwrap();
    let own = "0a1b2c3d-0000-4000-8000-00000000000a";
    let distro = |id: &str| Distro {
        id: id.to_owned(),
        name: "Ubuntu".to_owned(),
        user: "ana".to_owned(),
    };
    let place: Place = serde_json::from_value(json!({
        "id": "far", "at": "/home/ana/notes", "real": "/home/ana/notes", "in_a_distro": true,
    }))
    .unwrap();
    let given = |id: &str, real: &str| {
        let one = Placed {
            distro: Some(tisty_plugin::placed::Distro {
                name: "Ubuntu".to_owned(),
                id: id.to_owned(),
            }),
            real: real.into(),
            ..placed("far", home.path())
        };
        let all = serde_json::to_vec(&[one]).unwrap();
        serde_json::from_slice::<Places>(&all).unwrap()
    };
    let braced = "{0A1B2C3D-0000-4000-8000-00000000000A}";
    let notes = r"\\?\UNC\wsl.localhost\Ubuntu\home\ana\notes";
    let is = |all: &Places, distro: Option<&Distro>| still_given(all, &place, distro);
    assert!(is(&given(braced, notes), Some(&distro(own))));
    let other = r"\\wsl.localhost\Ubuntu\home\ana\other";
    assert!(!is(&given(braced, other), Some(&distro(own))));
    let another = "{0A1B2C3D-0000-4000-8000-00000000000B}";
    assert!(!is(&given(another, notes), Some(&distro(own))));
    assert!(!is(&given(braced, notes), None));
    assert_eq!(told_at(&place), "/home/ana/notes");
}

#[test]
fn a_yes_to_a_folder_taken_back_meanwhile_keeps_nothing() {
    let _alone = alone();
    let lab = Lab::new();
    lab.gives(&[placed("archive", &lab.archive)]);
    let (question, _) = lab.asks();
    lab.gives(&[]);
    let refused = agrees(lab.home.path(), &question).unwrap_err();
    assert_eq!(refused.code, "stopped");
    assert!(seen(lab.home.path(), ID).is_empty());
}

// In a distro of this computer, by the id whoever runs these gives.
#[test]
fn a_folder_given_in_a_distro_that_runs_is_the_one_it_works_in() {
    let Ok(id) = std::env::var("TISTY_WSL_ID") else {
        return;
    };
    let lab = Lab::new();
    let there = Distro::of(&id).unwrap();
    let may = pass(&record(&[KEEP, WSL]), "processes.keep");
    let private = lab.homes().1;
    let (place, distro) = on_this_computer(|here| {
        let named = |(one, _): &&(Registered, bool)| one.name == there.name;
        let one = here.distros().iter().find(named).unwrap().0.clone();
        let at = here.home_in(&one).unwrap().join("my archive");
        std::fs::create_dir_all(&at).unwrap();
        lab.gives(&[Placed {
            distro: Some(tisty_plugin::placed::Distro {
                name: one.name,
                id: one.id,
            }),
            ..placed("far", &at)
        }]);
        given(&private, ID, &|| may.needs(WSL), here, "far")
    })
    .unwrap()
    .unwrap();
    assert_eq!(distro.as_ref(), Some(&there));
    assert!(place.at.to_string_lossy().ends_with("/my archive"));
    assert!(place.at.to_string_lossy().starts_with('/'));
    assert_eq!(leads(&place), None);
    let all = placed::lasting(&private, ID).unwrap();
    assert!(still_given(&all, &place, Some(&there)));
    assert_eq!(lab.given("far").unwrap_err().word(), "denied");
}

#[test]
fn a_script_may_come_from_a_file_which_is_shown_and_is_read_only_when_it_is_asked_for() {
    let _alone = alone();
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let name = named("filed");
    let said = std::cell::RefCell::new("exit 0".to_owned());
    let filed = |_: &Thing| Ok((said.borrow().clone(), "/home/ana/tools/save.sh".to_owned()));
    let near = Near {
        placed: &nowhere,
        hung: &unhung,
        filed: &filed,
    };
    let from = json!({ "place": "tools", "file": "save.sh" });
    let asked = || {
        let args = json!({ "scripts": [{ "name": name, "from": from }] });
        let taken = wanted(ID, read(&args).unwrap(), &near).unwrap();
        question(home, &asked_by(), "main", taken).unwrap()
    };

    let (question, sheet) = asked();
    let one = &sheet.scripts[0];
    assert_eq!(one.script, "exit 0");
    assert_eq!(one.from.as_deref(), Some("/home/ana/tools/save.sh"));
    agrees(home, &question).unwrap();
    assert!(asked().1.whole);

    *said.borrow_mut() = "exit 1".to_owned();
    let Kept::Here(kept) = scripts::kept(home, ID, &name) else {
        panic!("the yes is gone");
    };
    assert_eq!(kept.print, tisty_core::attach::printed(b"exit 0"));
    let (_, sheet) = asked();
    assert!(!sheet.whole && sheet.scripts[0].again);

    for (more, field) in [
        (json!({ "from": from, "script": "exit 0" }), "from"),
        (json!({}), "script"),
    ] {
        let mut one = json!({ "name": name });
        one.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let args = json!({ "scripts": [one] });
        let refused = wanted(ID, read(&args).unwrap(), &near).unwrap_err();
        assert_eq!(refused, Fault::invalid(field));
    }
    assert_eq!(
        why(json!({ "scripts": [{ "name": name, "from": from }] })),
        Refused::Missing
    );
}

#[test]
fn whatever_the_person_does_to_a_script_is_said_to_the_plugin_that_watches_them() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/plugins");
    let said =
        |folder: &str| std::fs::read_to_string(here.join(folder).join("scripts.rs")).unwrap();
    let whole = ["kept", "running", "asking"].map(said).concat();
    for name in [
        "places_changed",
        "plugin_scripts_off",
        "plugin_script_pause",
        "plugin_script_forget",
        "plugin_scripts_yes",
    ] {
        let from = whole.split_once(&format!("pub fn {name}(")).unwrap().1;
        let body = from.split("\n}").next().unwrap();
        assert!(body.contains("changed(&tells("), "{name}");
    }
}

#[test]
fn its_plugin_is_told_once_the_list_already_says_what_changed() {
    let _alone = alone();
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let name = named("one");
    let args = json!({ "scripts": [{ "name": name, "script": "exit 0" }] });
    let question = asks(home, args).0;
    let heard = Mutex::new(Vec::new());
    let tells = |id: &str| {
        let all = cards(home, id, None, &untold).unwrap();
        let states: Vec<_> = all.iter().map(|one| one.state).collect();
        heard.lock().unwrap().push((id.to_owned(), states));
    };
    let last = || heard.lock().unwrap().pop().unwrap();
    let its = |states: &[ScriptState]| (ID.to_owned(), states.to_vec());

    changed(&tells, ID, || agrees(home, &question)).unwrap();
    assert_eq!(last(), its(&[ScriptState::Ready]));
    changed(&tells, ID, || pause(home, (ID, &name), true)).unwrap();
    assert_eq!(last(), its(&[ScriptState::Paused]));
    assert!(changed(&tells, ID, || pause(home, (ID, "none.sh"), true)).is_err());
    assert_eq!(last(), its(&[ScriptState::Paused]));
    changed(&tells, ID, || {
        scripts::forget(home, ID, &name).map_err(|_| Refusal::of("unwritable"))
    })
    .unwrap();
    assert_eq!(last(), its(&[]));
    assert!(heard.lock().unwrap().is_empty());
}
