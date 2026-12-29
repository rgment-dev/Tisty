use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;
use tisty_core::api::tasks::references::Asked;
use tisty_core::policy;

use crate::person;

struct Served {
    home: TempDir,
}

impl Served {
    fn new() -> Self {
        let served = Self {
            home: tempfile::tempdir().unwrap(),
        };
        served.person().begins("algo mio");
        served.person().lets_the_agent_in();
        served
    }

    fn person(&self) -> person::Person {
        person::Person::at(self.home.path())
    }

    fn file(&self, name: &str, bytes: &[u8]) -> String {
        let at = self.home.path().join(name);
        std::fs::write(&at, bytes).unwrap();
        at.to_string_lossy().into_owned()
    }

    fn connect(&self) -> Connection {
        self.connect_as("claude-code")
    }

    fn connect_as(&self, client: &str) -> Connection {
        let root = self.home.path();
        let mut child = Command::new(env!("CARGO_BIN_EXE_tisty"))
            .arg("mcp")
            .env("TISTY_DATA", root.join("data"))
            .env("TISTY_CONFIG", root.join("config"))
            .env("TISTY_CACHE", root.join("cache"))
            .env("TZ", "America/Santiago")
            .env("NO_COLOR", "1")
            .env("LANG", "en_US.UTF-8")
            .env_remove("LC_ALL")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let into = child.stdin.take().unwrap();
        let from = BufReader::new(child.stdout.take().unwrap());
        let mut talk = Connection {
            child,
            into,
            from,
            next: 0,
        };
        talk.send(
            "initialize",
            json!({ "protocolVersion": "2025-06-18", "capabilities": {},
                "clientInfo": { "name": client, "version": "1" } }),
        );
        talk
    }
}

struct Connection {
    child: Child,
    into: ChildStdin,
    from: BufReader<ChildStdout>,
    next: u64,
}

impl Connection {
    fn send(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let asked =
            json!({ "jsonrpc": "2.0", "id": self.next, "method": method, "params": params });
        writeln!(self.into, "{asked}").unwrap();
        self.into.flush().unwrap();
        let mut line = String::new();
        self.from.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    fn answer(&mut self, name: &str, args: Value) -> Value {
        let params = json!({ "name": name, "arguments": args });
        self.send("tools/call", params)["result"].clone()
    }

    fn call(&mut self, name: &str, args: Value) -> Value {
        let said = self.answer(name, args);
        assert_ne!(said["isError"], true, "{name}: {said}");
        said
    }

    fn refused(&mut self, name: &str, args: Value) -> String {
        let said = self.answer(name, args.clone());
        assert_eq!(said["isError"], true, "{name} {args}: {said}");
        text(&said).to_string()
    }

    fn read(&mut self, task: &str) -> Value {
        self.call("workspace_read", json!({ "task": task }))
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn shown(said: &Value) -> &Value {
    &said["structuredContent"]
}

fn text(said: &Value) -> &str {
    said["content"][0]["text"].as_str().unwrap_or_default()
}

const PULL: &str = "https://github.com/acme/app/pull/7";
const ISSUE: &str = "https://github.com/acme/app/issues/3";
const PAGE: &str = "https://example.com/guide";
const REPO: &str = "github.com/acme/app";
const HASH: &str = "0123456789abcdef0123456789abcdef01234567";
const SESSION: &str = "0f8fad5b-d9cb-469f-a165-70867728950e";
const GHO: &str = "gho_FAKEFAKEFAKE1234567890abcdef";

fn made(talk: &mut Connection, args: Value) -> String {
    let mut all = json!({ "for": "agent", "title": "Ship the export", "list": "Work" });
    for (key, one) in args.as_object().unwrap() {
        all[key] = one.clone();
    }
    let said = talk.call("task_create", all);
    shown(&said)["id"].as_str().unwrap().to_string()
}

fn adds(talk: &mut Connection, task: &str, references: Value) -> Value {
    talk.call(
        "task_update",
        json!({ "task": task, "add_references": references }),
    )
}

fn set(said: &Value) -> Vec<Value> {
    shown(said)["references_set"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn ref_of(entry: &Value) -> String {
    entry["ref"].as_str().unwrap().to_string()
}

fn listed(talk: &mut Connection, task: &str) -> Vec<Value> {
    let said = talk.call(
        "workspace_read",
        json!({ "task": task, "fields": ["references"] }),
    );
    shown(&said)["references"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn targets(all: &[Value]) -> Vec<&str> {
    all.iter()
        .filter_map(|one| one["target"].as_str())
        .collect()
}

fn opened(talk: &mut Connection, task: &str, reference: &str) -> Value {
    talk.call("workspace_read", json!({ "task": task, "ref": reference }))
}

fn part_of(said: &Value, at: usize) -> String {
    shown(said)["parts"][at]["id"].as_str().unwrap().to_string()
}

fn files_a_record(talk: &mut Connection, task: &str, record: Value) -> Value {
    talk.call(
        "task_note",
        json!({ "action": "add", "task": task, "body": "Filed", "record": record }),
    )
}

fn record_ref(talk: &mut Connection, task: &str) -> String {
    let read = talk.read(task);
    shown(&read)["prs"][0]["ref"].as_str().unwrap().to_string()
}

#[test]
fn a_new_task_keeps_references_on_itself_its_part_and_the_part_s_step() {
    let served = Served::new();
    let mut talk = served.connect();

    let said = talk.call(
        "task_create",
        json!({ "for": "agent", "title": "Ship the export", "list": "Work",
            "references": [{ "target": PULL }],
            "parts": [{ "title": "Check it", "steps": ["Run it"], "references": [
                { "target": ISSUE },
                { "target": PAGE, "title": "The guide", "step": "Run it" }] }] }),
    );

    let task = shown(&said)["id"].as_str().unwrap().to_string();
    let part = part_of(&said, 0);
    let all = set(&said);
    assert_eq!(all.len(), 3, "{said}");
    for one in &all {
        assert!(text(&said).contains(&ref_of(one)), "{}", text(&said));
    }
    assert_eq!(targets(&listed(&mut talk, &task)), [PULL]);
    let inside = listed(&mut talk, &part);
    assert_eq!(targets(&inside), [ISSUE, PAGE]);
    assert!(inside[0].get("step").is_none(), "{inside:?}");
    assert!(inside[1]["step"].as_str().unwrap().starts_with("s-"));
}

#[test]
fn one_bad_reference_writes_nothing_of_the_call_and_names_its_entry() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    let bad = json!([{ "target": PULL }, { "target": HASH }]);

    let updated = talk.refused(
        "task_update",
        json!({ "task": task, "title": "Another name", "add_references": bad }),
    );
    let created = talk.refused(
        "task_create",
        json!({ "for": "agent", "title": "Never made", "list": "Work", "references": bad }),
    );

    for why in [&updated, &created] {
        assert!(why.contains("entry 2"), "{why}");
        assert!(why.contains("Nothing was written"), "{why}");
    }
    let read = talk.read(&task);
    assert_eq!(shown(&read)["title"], json!("Ship the export"));
    assert!(listed(&mut talk, &task).is_empty());
    assert!(!served.person().open().contains("Never made"));
}

#[test]
fn every_stated_form_of_target_is_kept_as_its_kind() {
    let served = Served::new();
    let doc = served.person().writes_doc("# Notes on export\n\nText.\n");
    let at = served.file("sheet.md", b"# Sheet\n\nRows.\n");
    let mut talk = served.connect();
    let other = made(&mut talk, json!({ "title": "Another task" }));
    let task = made(&mut talk, json!({}));
    talk.call(
        "file_transfer",
        json!({ "action": "attach", "task": task, "path": at, "label": "The sheet" }),
    );
    let cases = [
        (json!({ "target": PULL }), "pr"),
        (json!({ "target": ISSUE }), "issue"),
        (json!({ "target": PAGE }), "web"),
        (json!({ "target": HASH, "repo": REPO }), "commit"),
        (
            json!({ "target": "feat/export", "kind": "branch", "repo": REPO }),
            "branch",
        ),
        (
            json!({ "target": "feat/tree", "kind": "worktree", "repo": REPO }),
            "worktree",
        ),
        (json!({ "target": SESSION, "kind": "session" }), "session"),
        (json!({ "target": doc, "kind": "doc" }), "doc"),
        (json!({ "target": other, "kind": "task" }), "task"),
        (json!({ "target": "The sheet", "kind": "file" }), "file"),
        (
            json!({ "target": "Ask at the desk", "kind": "other" }),
            "other",
        ),
    ];

    let said = adds(
        &mut talk,
        &task,
        cases.iter().map(|one| one.0.clone()).collect(),
    );

    let kinds: Vec<Value> = set(&said).iter().map(|one| one["kind"].clone()).collect();
    let asked: Vec<Value> = cases.iter().map(|one| json!(one.1)).collect();
    assert_eq!(kinds, asked, "{said}");
    let session = &set(&said)[6];
    assert_eq!(session["agent"], json!("claude-code"), "{session}");
    assert_eq!(listed(&mut talk, &task).len(), cases.len());
}

#[test]
fn a_batch_of_new_tasks_keeps_each_one_s_references() {
    let served = Served::new();
    let mut talk = served.connect();

    let said = talk.call(
        "task_create",
        json!({ "tasks": [
            { "for": "agent", "title": "One export", "list": "Work", "references": [{ "target": PULL }] },
            { "for": "agent", "title": "Two import", "list": "Work", "references": [{ "target": ISSUE }] },
        ] }),
    );

    let kept = served.person().state();
    for (title, target) in [("One export", PULL), ("Two import", ISSUE)] {
        let id = served.person().id_of(title);
        assert_eq!(
            targets(&listed(&mut talk, &id.to_string())),
            [target],
            "{said}"
        );
        assert_eq!(kept.tasks[&id].referred.len(), 1);
    }
}

#[test]
fn a_kind_and_a_title_are_read_from_the_address() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    let cases = [
        (
            "https://acme.atlassian.net/browse/PAY-120".to_string(),
            "ticket",
        ),
        (
            "https://www.figma.com/design/abc123/Checkout".into(),
            "design",
        ),
        (
            "https://github.com/acme/app/releases/tag/v1.2.0".into(),
            "release",
        ),
        (
            "https://github.com/acme/app/discussions/4".into(),
            "discussion",
        ),
        ("https://github.com/acme/app/actions/runs/555".into(), "run"),
        (
            format!("https://github.com/acme/app/commit/{HASH}"),
            "commit",
        ),
        (
            format!("https://github.com/acme/app/pull/12/commits/{HASH}"),
            "commit",
        ),
        (PULL.into(), "pr"),
        (ISSUE.into(), "issue"),
        (
            "https://github.com/acme/app/tree/feat/export".into(),
            "branch",
        ),
        (
            "https://www.notion.so/acme/Road-map-0123456789abcdef0123456789abcdef".into(),
            "page",
        ),
        (PAGE.into(), "web"),
    ];

    let said = adds(
        &mut talk,
        &task,
        cases.iter().map(|one| json!({ "target": one.0 })).collect(),
    );

    let all = set(&said);
    assert_eq!(all.len(), cases.len(), "{said}");
    for (one, (address, kind)) in all.iter().zip(&cases) {
        assert_eq!(one["kind"], json!(kind), "{address}: {said}");
    }
    assert_eq!(all[0]["title"], json!("PAY-120"), "{said}");
}

#[test]
fn only_a_kind_that_the_address_contradicts_is_hinted() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    let ticket = "https://acme.atlassian.net/browse/PAY-120";
    let cases = [
        (
            format!("https://github.com/acme/app/pull/13/commits/{HASH}"),
            "commit",
            None,
        ),
        (ticket.to_string(), "issue", Some("ticket")),
    ];

    for (target, kind, hint) in cases {
        let said = adds(
            &mut talk,
            &task,
            json!([{ "target": target, "kind": kind }]),
        );

        assert_eq!(set(&said)[0]["kind"], json!(kind), "{said}");
        assert_eq!(set(&said)[0]["reads_as"].as_str(), hint, "{said}");
        assert_eq!(text(&said).contains("reads as"), hint.is_some(), "{said}");
    }
}

#[test]
fn a_target_that_cannot_be_kept_is_refused_and_nothing_is_written() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    let many: Vec<Value> = (0..33)
        .map(|n| json!({ "target": format!("{PAGE}/{n}") }))
        .collect();
    let cases = [
        (json!([{ "target": HASH }]), "needs `repo`"),
        (
            json!([{ "target": "feat/export", "kind": "branch" }]),
            "needs `repo`",
        ),
        (
            json!([{ "target": "not a session", "kind": "session" }]),
            "not a session id",
        ),
        (
            json!([{ "target": "zzzzzzzz-0001", "kind": "doc" }]),
            "no document or task here",
        ),
        (
            json!([{ "target": task, "kind": "task" }]),
            "does not refer to itself",
        ),
        (
            json!([{ "target": "C:\\Users\\someone\\a.txt" }]),
            "path of this computer",
        ),
        (
            json!([{ "target": "/home/someone/a.txt", "kind": "other" }]),
            "path of this computer",
        ),
        (
            json!([{ "target": PAGE, "title": "/home/someone/a.txt" }]),
            "path of this computer",
        ),
        (
            json!([{ "target": PAGE, "title": "see /home/someone/a.txt" }]),
            "path of this computer",
        ),
        (json!([{ "target": PAGE, "kind": "folder" }]), "is no kind"),
        (Value::Array(many), "more than the 32"),
    ];

    for (references, told) in cases {
        let why = talk.refused(
            "task_update",
            json!({ "task": task, "add_references": references }),
        );

        assert!(why.contains(told), "{told}: {why}");
        assert!(why.contains("Nothing was written"), "{why}");
    }
    assert!(listed(&mut talk, &task).is_empty());
}

#[test]
fn a_target_put_again_adds_nothing_and_a_second_step_raises_it_to_the_task() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({ "steps": ["First", "Second"] }));
    let first = adds(
        &mut talk,
        &task,
        json!([{ "target": PAGE, "step": "First" }]),
    );

    let again = adds(
        &mut talk,
        &task,
        json!([{ "target": PAGE, "step": "First" }]),
    );
    let second = adds(
        &mut talk,
        &task,
        json!([{ "target": PAGE, "step": "Second" }]),
    );

    assert!(text(&again).contains("nothing changed"), "{}", text(&again));
    assert_eq!(set(&second)[0]["raised"], json!(true), "{second}");
    assert_eq!(set(&second)[0]["ref"], set(&first)[0]["ref"]);
    assert!(set(&second)[0].get("step").is_none(), "{second}");
    assert!(
        text(&second).contains("serves both steps"),
        "{}",
        text(&second)
    );
    assert_eq!(listed(&mut talk, &task).len(), 1);
}

#[test]
fn a_new_title_and_kind_keep_the_ref_and_a_new_target_gives_another() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    let held = ref_of(&set(&adds(&mut talk, &task, json!([{ "target": PAGE }])))[0]);

    let renamed = talk.call(
        "task_update",
        json!({ "task": task, "change_references": [{ "ref": held, "title": "Guide", "kind": "other" }] }),
    );
    let moved = talk.call(
        "task_update",
        json!({ "task": task, "change_references": [{ "ref": held, "target": ISSUE }] }),
    );

    assert_eq!(set(&renamed)[0]["ref"], json!(held));
    assert_eq!(set(&renamed)[0]["title"], json!("Guide"));
    assert_eq!(set(&renamed)[0]["kind"], json!("other"));
    let now = ref_of(&set(&moved)[0]);
    assert_ne!(now, held);
    assert_eq!(set(&moved)[0]["was_ref"], json!(held));
    assert!(text(&moved).contains(&held) && text(&moved).contains(&now));
    assert_eq!(shown(&moved)["was"]["references"][0]["ref"], json!(held));
    assert_eq!(shown(&moved)["was"]["references"][0]["target"], json!(PAGE));
    assert_eq!(targets(&listed(&mut talk, &task)), [ISSUE]);
}

#[test]
fn another_branch_or_commit_gives_another_ref_in_the_same_repo() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    let other_hash = "89abcdef0123456789abcdef0123456789abcdef";
    let cases = [
        (
            json!({ "target": "feat/export", "kind": "branch", "repo": REPO }),
            "branch",
            "feat/import",
        ),
        (
            json!({ "target": HASH, "repo": REPO }),
            "commit",
            other_hash,
        ),
    ];

    for (reference, field, next) in cases {
        let held = ref_of(&set(&adds(&mut talk, &task, json!([reference])))[0]);

        let said = talk.call(
            "task_update",
            json!({ "task": task, "change_references": [{ "ref": held, "target": next }] }),
        );

        assert_ne!(ref_of(&set(&said)[0]), held, "{said}");
        assert_eq!(set(&said)[0][field], json!(next), "{said}");
        assert_eq!(set(&said)[0]["repo"], json!(REPO), "{said}");
    }
}

#[test]
fn a_null_step_puts_the_reference_on_the_task() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({ "steps": ["First"] }));
    let held = ref_of(
        &set(&adds(
            &mut talk,
            &task,
            json!([{ "target": PAGE, "step": "First" }]),
        ))[0],
    );

    let said = talk.call(
        "task_update",
        json!({ "task": task, "change_references": [{ "ref": held, "step": null }] }),
    );

    assert!(set(&said)[0].get("step").is_none(), "{said}");
    assert!(listed(&mut talk, &task)[0].get("step").is_none());
}

#[test]
fn a_reference_moves_between_a_mother_and_her_parts_and_nowhere_else() {
    let served = Served::new();
    let mut talk = served.connect();
    let said = talk.call(
        "task_create",
        json!({ "for": "agent", "title": "Ship the export", "list": "Work",
            "parts": [{ "title": "One" }, { "title": "Two" }] }),
    );
    let mother = shown(&said)["id"].as_str().unwrap().to_string();
    let (one, two) = (part_of(&said, 0), part_of(&said, 1));
    let stranger = made(&mut talk, json!({ "title": "Unrelated" }));
    let held = ref_of(&set(&adds(&mut talk, &one, json!([{ "target": PAGE }])))[0]);
    let mut here = one.clone();
    let mut at = held;

    for there in [&mother, &one, &two] {
        let moved = talk.call(
            "task_update",
            json!({ "task": here, "change_references": [{ "ref": at, "to": there }] }),
        );

        assert_eq!(set(&moved)[0]["task"], json!(there), "{moved}");
        assert_eq!(targets(&listed(&mut talk, there)), [PAGE]);
        assert!(listed(&mut talk, &here).is_empty());
        at = ref_of(&set(&moved)[0]);
        here = there.clone();
    }
    let why = talk.refused(
        "task_update",
        json!({ "task": here, "change_references": [{ "ref": at, "to": stranger }] }),
    );
    assert!(why.contains("is neither"), "{why}");
    assert_eq!(targets(&listed(&mut talk, &here)), [PAGE]);
}

#[test]
fn a_reference_moved_where_its_target_is_a_record_says_so() {
    let served = Served::new();
    let mut talk = served.connect();
    let said = talk.call(
        "task_create",
        json!({ "for": "agent", "title": "Ship the export", "list": "Work",
            "parts": [{ "title": "One" }] }),
    );
    let mother = shown(&said)["id"].as_str().unwrap().to_string();
    let one = part_of(&said, 0);
    files_a_record(
        &mut talk,
        &mother,
        json!({ "kind": "pr", "stage": "open", "url": PULL }),
    );
    let record = record_ref(&mut talk, &mother);
    let held = ref_of(&set(&adds(&mut talk, &one, json!([{ "target": PULL }])))[0]);

    let moved = talk.call(
        "task_update",
        json!({ "task": one, "change_references": [{ "ref": held, "to": mother }] }),
    );

    assert_eq!(set(&moved)[0]["recorded"], json!(record), "{moved}");
    assert!(text(&moved).contains(&record), "{}", text(&moved));
    assert!(listed(&mut talk, &one).is_empty());
    assert!(listed(&mut talk, &mother).is_empty());
}

#[test]
fn a_target_that_is_already_a_record_adds_nothing_and_names_it() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    files_a_record(
        &mut talk,
        &task,
        json!({ "kind": "pr", "stage": "open", "url": PULL }),
    );
    let record = record_ref(&mut talk, &task);

    let said = adds(&mut talk, &task, json!([{ "target": PULL }]));

    assert_eq!(set(&said)[0]["recorded"], json!(record), "{said}");
    assert!(text(&said).contains("nothing was added"), "{}", text(&said));
    assert!(listed(&mut talk, &task).is_empty());
}

#[test]
fn a_removed_reference_comes_back_in_the_answer() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    let held = ref_of(
        &set(&adds(
            &mut talk,
            &task,
            json!([{ "target": PAGE, "title": "Guide" }]),
        ))[0],
    );

    let said = talk.call(
        "task_update",
        json!({ "task": task, "remove_references": [held] }),
    );

    let was = &shown(&said)["was"]["references"][0];
    assert_eq!(was["ref"], json!(held), "{said}");
    assert_eq!(was["target"], json!(PAGE));
    assert_eq!(was["title"], json!("Guide"));
    assert!(listed(&mut talk, &task).is_empty());
}

#[test]
fn a_record_or_a_link_only_in_the_words_is_not_removed_and_the_way_out_is_told() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    talk.call(
        "task_note",
        json!({ "action": "add", "task": task, "body": format!("See [the guide]({PAGE})") }),
    );
    files_a_record(
        &mut talk,
        &task,
        json!({ "kind": "pr", "stage": "open", "url": PULL }),
    );
    let record = record_ref(&mut talk, &task);
    let loose = ref_of(&listed(&mut talk, &task)[0]);
    let cases = [
        (record, "stage: \"discarded\""),
        (loose, "when those words change"),
    ];

    for (reference, told) in cases {
        let why = talk.refused(
            "task_update",
            json!({ "task": task, "remove_references": [reference] }),
        );

        assert!(why.contains(told), "{told}: {why}");
    }
}

#[test]
fn changing_a_link_only_in_the_words_makes_it_a_reference() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    talk.call(
        "task_note",
        json!({ "action": "add", "task": task, "body": format!("See [the guide]({PAGE})") }),
    );
    let loose = listed(&mut talk, &task)[0].clone();
    assert_eq!(loose["in_its_words"], json!(true), "{loose}");

    talk.call(
        "task_update",
        json!({ "task": task, "change_references": [{ "ref": ref_of(&loose), "title": "Guide" }] }),
    );

    let all = listed(&mut talk, &task);
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0]["title"], json!("Guide"));
    assert!(all[0].get("in_its_words").is_none(), "{all:?}");
}

#[test]
fn a_task_the_person_closed_takes_references_but_no_new_title() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    served.person().closes(person::task(&task));

    adds(&mut talk, &task, json!([{ "target": PAGE }]));
    let why = talk.refused(
        "task_update",
        json!({ "task": task, "title": "Another name", "add_references": [{ "target": ISSUE }] }),
    );

    assert_eq!(targets(&listed(&mut talk, &task)), [PAGE], "{why}");
    let read = talk.read(&task);
    assert_eq!(shown(&read)["title"], json!("Ship the export"));
}

#[test]
fn a_dropped_task_takes_no_reference() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    served.person().drops(person::task(&task));

    talk.refused(
        "task_update",
        json!({ "task": task, "add_references": [{ "target": PAGE }] }),
    );

    let kept = served.person().state();
    assert!(kept.tasks[&person::task(&task)].referred.is_empty());
}

#[test]
fn a_reference_holds_nothing_back() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({ "references": [{ "target": PULL }] }));
    let read = talk.read(&task);
    assert!(shown(&read).get("up_next").is_none(), "{read}");

    let said = talk.call(
        "task_resolve",
        json!({ "task": task, "outcome": "done", "body": "Shipped" }),
    );

    assert!(text(&said).contains("Said done"), "{said}");
    assert!(shown(&said).get("left_open").is_none(), "{said}");
}

#[test]
fn a_secret_in_a_reference_s_address_is_cut_and_told() {
    let served = Served::new();
    let mut talk = served.connect();
    let address = format!("https://example.com/build?access_token={GHO}");

    let created = talk.call(
        "task_create",
        json!({ "for": "agent", "title": "Ship the export", "list": "Work",
            "references": [{ "target": address }] }),
    );
    let task = made(&mut talk, json!({ "title": "Another task" }));
    let updated = adds(&mut talk, &task, json!([{ "target": address }]));

    for said in [&created, &updated] {
        assert!(shown(said)["secrets_dropped"].is_array(), "{said}");
        assert!(!said.to_string().contains(GHO), "{said}");
    }
    assert!(!json!(listed(&mut talk, &task)).to_string().contains(GHO));
}

#[test]
fn only_a_secret_in_an_address_is_told_as_taken_out() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    let cases = [
        (
            "https://example.com/a?api_key=Xy12Ab34Cd56Ef78",
            Some("key"),
        ),
        ("https://bob:Xy12Ab34Cd56@x.example/a", Some("password")),
        ("https://bob@x.example/b", None),
    ];

    for (address, told) in cases {
        let said = adds(&mut talk, &task, json!([{ "target": address }]));

        match told {
            Some(told) => {
                let dropped = shown(&said)["secrets_dropped"].to_string();
                assert!(dropped.contains(told), "{address}: {said}");
                assert!(!said.to_string().contains("Xy12Ab34Cd56"), "{said}");
            }
            None => assert!(shown(&said).get("secrets_dropped").is_none(), "{said}"),
        }
    }
}

#[test]
fn a_link_that_is_a_key_itself_is_refused() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    let hook = [
        "https://hooks.slack",
        ".com/services/",
        "T000/B000/",
        "FAKEfake1234",
    ]
    .concat();

    let why = talk.refused(
        "task_update",
        json!({ "task": task, "add_references": [{ "target": hook }] }),
    );

    assert!(why.contains("a key itself"), "{why}");
    assert!(!why.contains("FAKEfake1234"), "{why}");
    assert!(listed(&mut talk, &task).is_empty());
}

#[test]
fn a_new_task_s_reference_names_a_step_whose_secret_was_taken_out() {
    let served = Served::new();
    let mut talk = served.connect();
    let step = format!("Deploy with {GHO}");

    let task = made(
        &mut talk,
        json!({ "steps": [step], "references": [{ "target": PAGE, "step": step }] }),
    );

    let all = listed(&mut talk, &task);
    assert!(
        all[0]["step"].as_str().unwrap().starts_with("s-"),
        "{all:?}"
    );
}

#[test]
fn a_record_whose_url_is_another_kind_is_refused_with_the_way_out() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({ "steps": ["First"] }));
    let ticket = "https://acme.atlassian.net/browse/APP-12";
    let cases = [
        (
            json!({ "kind": "issue", "stage": "open", "url": ticket }),
            "add_references",
        ),
        (
            json!({ "kind": "pr", "stage": "open", "url": ISSUE }),
            "kind: \"issue\"",
        ),
        (
            json!({ "kind": "ticket", "stage": "open", "url": ticket }),
            "add_references",
        ),
    ];

    for (record, told) in cases {
        let why = talk.refused(
            "task_note",
            json!({ "action": "add", "task": task, "body": "Filed", "step": "First", "record": record }),
        );

        assert!(why.contains(told), "{told}: {why}");
        if told == "add_references" {
            assert!(why.contains("\"step\""), "{why}");
        }
    }
    assert!(
        served.person().state().tasks[&person::task(&task)]
            .records
            .is_empty()
    );
}

#[test]
fn a_record_that_reads_as_its_kind_is_accepted_and_moves_on() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    files_a_record(
        &mut talk,
        &task,
        json!({ "kind": "pr", "stage": "open", "url": format!("{PULL}/commits/{HASH}") }),
    );
    files_a_record(
        &mut talk,
        &task,
        json!({ "kind": "issue", "stage": "open", "title": "No address yet" }),
    );
    let record = record_ref(&mut talk, &task);

    files_a_record(
        &mut talk,
        &task,
        json!({ "ref": record, "stage": "merged" }),
    );

    let kept = served.person().state();
    assert_eq!(kept.tasks[&person::task(&task)].records.len(), 2);
}

#[test]
fn references_sent_to_a_note_are_pointed_to_task_update() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));

    let why = talk.refused(
        "task_note",
        json!({ "action": "add", "task": task, "body": "Filed", "references": [{ "target": PAGE }] }),
    );

    assert!(why.contains("`task_update` (`add_references`)"), "{why}");
}

#[test]
fn a_reading_carries_each_reference_in_its_text_and_in_its_fields() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({ "steps": ["First"] }));
    adds(
        &mut talk,
        &task,
        json!([
            { "target": PAGE, "title": "The guide", "step": "First" },
            { "target": "feat/export", "kind": "branch", "repo": REPO, "title": "Work branch" },
            { "target": HASH, "repo": REPO, "title": "The fix" }
        ]),
    );

    let read = talk.read(&task);

    let all = shown(&read)["references"].as_array().unwrap();
    let of = |kind: &str| all.iter().find(|one| one["kind"] == kind).unwrap();
    assert_eq!(of("web")["target"], json!(PAGE));
    assert_eq!(of("web")["title"], json!("The guide"));
    let step = of("web")["step"].as_str().unwrap();
    assert_eq!(of("branch")["repo"], json!(REPO));
    assert_eq!(of("branch")["branch"], json!("feat/export"));
    assert_eq!(of("commit")["commit"], json!(HASH));
    let said = text(&read);
    for told in [
        "[web] The guide",
        PAGE,
        "[branch] Work branch",
        "`feat/export`",
        "[commit] The fix",
    ] {
        assert!(said.contains(told), "{told}: {said}");
    }
    assert!(said.contains(&format!("(step {step})")), "{said}");
}

#[test]
fn adding_a_reference_renames_no_step_and_no_record() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({ "steps": ["First", "Second"] }));
    files_a_record(
        &mut talk,
        &task,
        json!({ "kind": "pr", "stage": "open", "url": PULL }),
    );
    let before = talk.read(&task);

    adds(
        &mut talk,
        &task,
        json!([{ "target": PAGE }, { "target": ISSUE }]),
    );

    let after = talk.read(&task);
    assert_eq!(shown(&after)["steps"], shown(&before)["steps"]);
    assert_eq!(shown(&after)["prs"], shown(&before)["prs"]);
}

#[test]
fn a_long_list_of_a_kind_is_cut_to_five_and_counted_unless_asked_for() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    let seven: Vec<Value> = (0..7)
        .map(|n| json!({ "target": format!("{PAGE}/{n}") }))
        .collect();
    adds(&mut talk, &task, Value::Array(seven));

    let read = talk.read(&task);

    assert_eq!(shown(&read)["references"].as_array().unwrap().len(), 5);
    assert_eq!(shown(&read)["references_left"], json!({ "web": 2 }));
    assert!(text(&read).contains("2 web not listed"), "{}", text(&read));
    assert_eq!(listed(&mut talk, &task).len(), 7);
}

#[test]
fn an_index_with_many_references_stays_within_its_size() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    let title = "a long name of a reference ".repeat(6);
    for round in 0..3 {
        let many: Vec<Value> = (0..32)
            .map(|n| {
                let n = round * 32 + n;
                let target = match n % 4 {
                    0 => format!("https://github.com/acme/app/pull/{n}"),
                    1 => format!("https://github.com/acme/app/issues/{n}"),
                    2 => format!("https://example.com/page/{n}"),
                    _ => format!("{n:040x}"),
                };
                let mut one = json!({ "target": target, "title": format!("{title}{n}") });
                if n % 4 == 3 {
                    one["repo"] = json!(REPO);
                }
                one
            })
            .collect();
        adds(&mut talk, &task, Value::Array(many));
    }

    let read = talk.read(&task);

    assert!(text(&read).chars().count() <= 8_000, "{}", text(&read));
    let fields = shown(&read).to_string();
    assert!(fields.chars().count() <= 8_000, "{fields}");
    let listed_now = shown(&read)["references"].as_array().map_or(0, Vec::len);
    let left: u64 = shown(&read)["references_left"]
        .as_object()
        .unwrap()
        .values()
        .filter_map(Value::as_u64)
        .sum();
    assert_eq!(listed_now as u64 + left, 96, "{fields}");
}

#[test]
fn kept_brings_every_link_only_when_asked_and_never_repeats_the_references() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    let loose = "https://example.com/loose";
    talk.call(
        "task_note",
        json!({ "action": "add", "task": task, "body": format!("See [loose]({loose})") }),
    );
    adds(&mut talk, &task, json!([{ "target": PAGE }]));
    let links = |said: &Value| -> Vec<String> {
        shown(said)["kept"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one["target"].as_str().map(str::to_string))
            .collect()
    };

    let plain = talk.read(&task);
    let asked = talk.call(
        "workspace_read",
        json!({ "task": task, "fields": ["kept"] }),
    );

    assert!(
        !links(&plain).iter().any(|one| one == PAGE || one == loose),
        "{plain}"
    );
    let all = links(&asked);
    assert!(all.iter().any(|one| one == PAGE), "{asked}");
    assert!(all.iter().any(|one| one == loose), "{asked}");
}

#[test]
fn a_pull_request_put_as_a_reference_is_not_listed_again_as_linked() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    talk.call(
        "task_note",
        json!({ "action": "add", "task": task, "body": "Follows https://github.com/acme/app/pull/9" }),
    );
    adds(&mut talk, &task, json!([{ "target": PULL }]));
    let linked = |said: &Value| -> Vec<u64> {
        shown(said)["prs_linked"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one["number"].as_u64())
            .collect()
    };

    let plain = talk.read(&task);
    let prs = talk.call("workspace_read", json!({ "task": task, "fields": ["prs"] }));

    assert_eq!(linked(&plain), [9], "{plain}");
    let mut alone = linked(&prs);
    alone.sort_unstable();
    assert_eq!(alone, [7, 9], "{prs}");
}

#[test]
fn a_mother_lists_her_own_and_counts_each_part_s_by_kind() {
    let served = Served::new();
    let mut talk = served.connect();
    let said = talk.call(
        "task_create",
        json!({ "for": "agent", "title": "Ship the export", "list": "Work",
            "references": [{ "target": PAGE }],
            "parts": [{ "title": "One", "references": [{ "target": ISSUE }, { "target": PULL }] }] }),
    );
    let mother = shown(&said)["id"].as_str().unwrap().to_string();
    let part = part_of(&said, 0);
    let inside = ref_of(&set(&said)[1]);

    let read = talk.read(&mother);
    let why = talk.refused("workspace_read", json!({ "task": mother, "ref": inside }));

    assert_eq!(
        targets(shown(&read)["references"].as_array().unwrap()),
        [PAGE]
    );
    assert_eq!(
        shown(&read)["parts"][0]["references"],
        json!({ "issue": 1, "pr": 1 })
    );
    assert!(why.contains(&part), "{why}");
}

#[test]
fn a_step_counts_its_references_and_opening_it_lists_them() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(
        &mut talk,
        json!({ "steps": ["First"], "references": [
            { "target": PAGE, "step": "First" }, { "target": ISSUE, "step": "First" }] }),
    );

    let read = talk.read(&task);
    let step = shown(&read)["steps"][0].clone();
    let detail = opened(&mut talk, &task, step["ref"].as_str().unwrap());

    assert_eq!(step["references"], json!(2), "{read}");
    assert_eq!(
        shown(&detail)["references"].as_array().unwrap().len(),
        2,
        "{detail}"
    );
    assert!(text(&detail).contains(PAGE) && text(&detail).contains(ISSUE));
}

#[test]
fn opening_a_reference_tells_how_to_reach_what_it_points_at() {
    let served = Served::new();
    let doc = served.person().writes_doc("# Notes on export\n\nText.\n");
    let at = served.file("sheet.md", b"# Sheet\n\nRevenue grew.\n");
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    talk.call(
        "file_transfer",
        json!({ "action": "attach", "task": task, "path": at, "label": "The sheet" }),
    );
    let cases = [
        (
            json!({ "target": HASH, "repo": REPO }),
            format!("git show {HASH}"),
        ),
        (
            json!({ "target": "feat/tree", "kind": "worktree", "repo": REPO }),
            "git worktree list".into(),
        ),
        (
            json!({ "target": SESSION, "kind": "session" }),
            format!("claude --resume {SESSION}"),
        ),
        (
            json!({ "target": doc, "kind": "doc" }),
            format!("`doc` {doc:?}"),
        ),
        (
            json!({ "target": "The sheet", "kind": "file" }),
            "Revenue grew.".into(),
        ),
    ];

    for (reference, told) in cases {
        let held = ref_of(&set(&adds(&mut talk, &task, json!([reference])))[0]);

        let said = opened(&mut talk, &task, &held);

        assert!(text(&said).contains(&told), "{told}: {}", text(&said));
        assert_eq!(shown(&said)["ref"], json!(held));
    }
}

#[test]
fn a_reference_to_a_task_the_person_hid_shows_nothing_of_its_title() {
    let served = Served::new();
    let mut talk = served.connect();
    let other = made(&mut talk, json!({ "title": "Surprise party" }));
    let task = made(&mut talk, json!({}));
    let held = ref_of(
        &set(&adds(
            &mut talk,
            &task,
            json!([{ "target": other, "kind": "task" }]),
        ))[0],
    );
    served.person().hides(person::task(&other));

    let read = talk.read(&task);
    let one = opened(&mut talk, &task, &held);

    for said in [read, one] {
        assert!(!said.to_string().contains("Surprise party"), "{said}");
    }
}

#[test]
fn a_reference_to_a_document_kept_from_agents_shows_nothing_of_its_title() {
    for agents in ["closed", "ask"] {
        let served = Served::new();
        let doc = served.person().writes_doc("# Notes\n\nText.\n");
        let mut talk = served.connect();
        let task = made(&mut talk, json!({ "steps": ["First"] }));
        let target = tisty_core::api::documents::address::of_file(&doc);
        served.person().refers(
            person::task(&task),
            Asked {
                target: Some(target),
                title: Some("Surprise party".into()),
                ..Asked::default()
            },
        );
        served
            .person()
            .sets_the_policy(policy::DOC, json!({ "agents": agents }));
        let held = ref_of(&listed(&mut talk, &task)[0]);
        let forms = [
            json!({}),
            json!({ "fields": ["references"] }),
            json!({ "fields": ["kept"] }),
            json!({ "ref": held }),
            json!({ "view": "trail" }),
        ];

        for mut form in forms {
            form["task"] = json!(task);

            let said = talk.call("workspace_read", form.clone());

            assert!(
                !said.to_string().contains("Surprise party"),
                "{agents} {form}: {said}"
            );
        }
        let other = made(&mut talk, json!({ "title": "Another task" }));
        let why = talk.refused(
            "task_update",
            json!({ "task": other, "add_references": [{ "target": doc, "kind": "doc" }] }),
        );
        assert!(why.contains("no document or task here"), "{agents}: {why}");
    }
}

#[test]
fn the_trail_names_a_reference_s_steps_by_their_ref() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({ "steps": ["First", "Second"] }));
    let held = ref_of(
        &set(&adds(
            &mut talk,
            &task,
            json!([{ "target": PAGE, "step": "First" }]),
        ))[0],
    );
    talk.call(
        "task_update",
        json!({ "task": task, "change_references": [{ "ref": held, "step": "Second" }] }),
    );

    let said = talk.call("workspace_read", json!({ "task": task, "view": "trail" }));

    let kept = served.person().state();
    for step in &kept.tasks[&person::task(&task)].steps {
        assert!(!said.to_string().contains(&step.id.to_string()), "{said}");
    }
    let last = shown(&said)["trail"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    let moved = &last["changes"][0];
    assert!(moved["from"].as_str().unwrap().starts_with("s-"), "{said}");
    assert!(moved["to"].as_str().unwrap().starts_with("s-"), "{said}");
}

#[test]
fn another_client_is_told_of_references_and_not_of_the_notes_that_back_them() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({ "title": "Alpha" }));
    talk.call(
        "task_note",
        json!({ "action": "add", "task": task, "body": "Halfway" }),
    );
    adds(
        &mut talk,
        &task,
        json!([{ "target": PAGE }, { "target": ISSUE }]),
    );
    let mut other = served.connect_as("codex");

    let said = other.call(
        "workspace_resume",
        json!({ "since": "2026-01-01T00:00:00Z" }),
    );

    let moved = shown(&said)["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["id"] == json!(task))
        .unwrap()["moved"]
        .to_string();
    assert!(moved.contains("1 note, 2 references"), "{moved}");
}

#[test]
fn a_reference_asked_for_on_a_second_step_is_told_once_more_and_not_twice() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({ "steps": ["First", "Second"] }));
    for step in ["First", "Second"] {
        let asked = json!([{ "target": PAGE, "step": step, "title": step }]);
        assert_eq!(set(&adds(&mut talk, &task, asked)).len(), 1);
    }

    let said = served.connect_as("codex").call(
        "workspace_resume",
        json!({ "since": "2026-01-01T00:00:00Z" }),
    );
    let trail = talk.call("workspace_read", json!({ "task": task, "view": "trail" }));

    let moved = shown(&said)["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["id"] == json!(task))
        .unwrap()["moved"]
        .to_string();
    assert!(moved.contains("2 references"), "{moved}");
    assert!(!moved.contains("note"), "{moved}");
    let told = shown(&trail)["trail"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one.to_string().contains(PAGE) || one.to_string().contains("eferred"))
        .count();
    assert_eq!(told, 2, "{trail}");
    assert_eq!(listed(&mut talk, &task).len(), 1);
}

#[test]
fn putting_a_reference_does_not_make_a_task_the_last_one_worked_on() {
    let served = Served::new();
    let mut talk = served.connect();
    let worked = made(&mut talk, json!({ "title": "Alpha" }));
    let referred = made(&mut talk, json!({ "title": "Beta" }));
    talk.call(
        "task_note",
        json!({ "action": "add", "task": worked, "body": "Halfway" }),
    );
    adds(&mut talk, &referred, json!([{ "target": PAGE }]));

    let said = served.connect().call("workspace_resume", json!({}));

    assert_eq!(shown(&said)["last"]["id"], json!(worked), "{said}");
}

#[test]
fn a_task_not_read_in_layers_lists_its_references_and_opens_one() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    let held = ref_of(
        &set(&adds(
            &mut talk,
            &task,
            json!([{ "target": PAGE, "title": "The guide" }]),
        ))[0],
    );
    served.person().kept_before_layers();
    let mut talk = served.connect();

    let read = talk.read(&task);
    let one = opened(&mut talk, &task, &held);

    assert!(!person::dual::layered(&read), "{read}");
    assert!(
        text(&read).contains(&format!("{held} [web] The guide")),
        "{}",
        text(&read)
    );
    assert_eq!(shown(&read)["references"][0]["ref"], json!(held));
    assert_eq!(shown(&one)["target"], json!(PAGE), "{one}");
}

#[test]
fn words_with_a_link_in_them_are_kept_as_text_and_a_spaced_address_is_told_apart_from_a_key() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    let words = "Ask Ana about https://example.com/guide";

    let kept = set(&adds(
        &mut talk,
        &task,
        json!([{ "target": words, "kind": "other" }]),
    ));
    let why = talk.refused(
        "task_update",
        json!({ "task": task, "add_references": [{ "target": "https://example.com/My Doc" }] }),
    );

    assert_eq!(kept[0]["title"], json!(words));
    assert!(why.contains("%20"), "{why}");
    assert!(!why.contains("a key itself"), "{why}");
}

#[test]
fn a_hidden_task_is_not_there_however_it_is_named() {
    let served = Served::new();
    let mut talk = served.connect();
    let other = made(&mut talk, json!({ "title": "Surprise party" }));
    let task = made(&mut talk, json!({}));
    served.person().hides(person::task(&other));
    let ways = [
        json!({ "target": other, "kind": "task" }),
        json!({ "target": format!("tisty:task/{other}") }),
        json!({ "target": format!("tisty://task?id={other}") }),
    ];

    for way in ways {
        let why = talk.refused(
            "task_update",
            json!({ "task": task, "add_references": [way.clone()] }),
        );

        assert!(why.contains("no document or task here"), "{way}: {why}");
    }
    assert!(listed(&mut talk, &task).is_empty());
}

#[test]
fn the_trail_keeps_the_title_of_a_hidden_document_out_after_it_is_renamed_and_taken_off() {
    let served = Served::new();
    let doc = served.person().writes_doc("# Notes\n\nText.\n");
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    let held = ref_of(
        &set(&adds(
            &mut talk,
            &task,
            json!([{ "target": doc, "kind": "doc", "title": "Surprise party" }]),
        ))[0],
    );
    for change in [
        json!({ "change_references": [{ "ref": held, "title": "Secret trip" }] }),
        json!({ "remove_references": [held] }),
    ] {
        let mut call = change;
        call["task"] = json!(task);
        talk.call("task_update", call);
    }
    let seen = talk.call("workspace_read", json!({ "task": task, "view": "trail" }));
    assert!(seen.to_string().contains("Secret trip"), "{seen}");
    served
        .person()
        .sets_the_policy(policy::DOC, json!({ "agents": "closed" }));

    let said = talk.call("workspace_read", json!({ "task": task, "view": "trail" }));

    for title in ["Surprise party", "Secret trip"] {
        assert!(!said.to_string().contains(title), "{title}: {said}");
    }
}

#[test]
fn a_reference_led_elsewhere_leaves_behind_the_title_of_what_is_hidden() {
    for target in [
        json!("https://example.com/guide"),
        json!("0f8e2c1a-1111-4222-8333-944455556666"),
    ] {
        let served = Served::new();
        let doc = served.person().writes_doc("# Notes\n\nText.\n");
        let mut talk = served.connect();
        let task = made(&mut talk, json!({}));
        served.person().refers(
            person::task(&task),
            Asked {
                target: Some(tisty_core::api::documents::address::of_file(&doc)),
                title: Some("Surprise party".into()),
                ..Asked::default()
            },
        );
        served
            .person()
            .sets_the_policy(policy::DOC, json!({ "agents": "closed" }));
        let held = ref_of(&listed(&mut talk, &task)[0]);
        let kind = match target.as_str().unwrap().starts_with("http") {
            true => "web",
            false => "session",
        };

        let said = talk.call(
            "task_update",
            json!({ "task": task, "change_references": [{ "ref": held, "target": target, "kind": kind }] }),
        );

        let read = talk.call("workspace_read", json!({ "task": task }));
        let trail = talk.call("workspace_read", json!({ "task": task, "view": "trail" }));
        for one in [said, read, trail] {
            assert!(
                !one.to_string().contains("Surprise party"),
                "{target}: {one}"
            );
        }
    }
}

#[test]
fn a_new_title_on_a_reference_to_what_is_hidden_is_told_as_a_change() {
    let served = Served::new();
    let mut talk = served.connect();
    let other = made(&mut talk, json!({ "title": "Surprise party" }));
    let task = made(&mut talk, json!({}));
    let held = ref_of(
        &set(&adds(
            &mut talk,
            &task,
            json!([{ "target": other, "kind": "task" }]),
        ))[0],
    );
    served.person().hides(person::task(&other));

    let said = talk.call(
        "task_update",
        json!({ "task": task, "change_references": [{ "ref": held, "title": "Mine" }] }),
    );

    assert!(text(&said).contains("changed ref-"), "{said}");
    assert!(shown(&said)["was"].is_object(), "{said}");
    assert!(!said.to_string().contains("Surprise party"), "{said}");
}

#[test]
fn a_link_to_a_hidden_task_and_the_page_of_one_do_not_become_references() {
    let served = Served::new();
    let mut talk = served.connect();
    let other = made(&mut talk, json!({ "title": "Surprise party" }));
    talk.call(
        "doc_edit",
        json!({ "doc": other, "mode": "append", "content": "More on it." }),
    );
    let task = made(
        &mut talk,
        json!({ "description": format!("See [it](tisty:task/{other}).") }),
    );
    let held = ref_of(&listed(&mut talk, &task)[0]);
    served.person().hides(person::task(&other));
    let page = served
        .person()
        .state()
        .docs
        .values()
        .find(|one| one.task_of == Some(person::task(&other)))
        .map(|one| one.file.clone())
        .unwrap();

    for call in [
        json!({ "change_references": [{ "ref": held, "title": "Mine" }] }),
        json!({ "add_references": [{ "target": page, "kind": "doc" }] }),
    ] {
        let mut asked = call.clone();
        asked["task"] = json!(task);

        let why = talk.refused("task_update", asked);

        assert!(why.contains("no document or task here"), "{call}: {why}");
    }
}

#[test]
fn a_target_that_is_not_there_is_the_one_a_change_names() {
    let served = Served::new();
    let mut talk = served.connect();
    let hidden = made(&mut talk, json!({ "title": "Surprise party" }));
    let task = made(&mut talk, json!({}));
    let held = ref_of(&set(&adds(&mut talk, &task, json!([{ "target": PAGE }])))[0]);
    served.person().hides(person::task(&hidden));

    for target in [hidden.as_str(), "01ARZ3NDEKTSV4RRFFQ69G5FAV"] {
        let why = talk.refused(
            "task_update",
            json!({ "task": task, "change_references": [{ "ref": held, "target": target, "kind": "task" }] }),
        );

        assert!(
            why.contains(&format!("{target:?} is no document or task here")),
            "{why}"
        );
    }
}

#[test]
fn a_path_of_a_computer_is_told_from_a_route_however_it_is_written() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({}));
    let paths = [
        "file:///C:/Users/someone/a.txt",
        "`C:\\Users\\someone\\b.txt`",
        "\\\\server\\share\\a.txt",
        "see file:///home/someone/a.txt",
        "~/notes/a.txt",
        "[/home/someone/a.txt]",
        "/Users/someone/a.txt",
    ];
    for path in paths {
        for one in [
            json!({ "target": PAGE, "title": path }),
            json!({ "target": path, "kind": "other" }),
        ] {
            let why = talk.refused(
                "task_update",
                json!({ "task": task, "add_references": [one.clone()] }),
            );
            assert!(why.contains("path of this computer"), "{one}: {why}");
        }
    }

    for title in [
        "GET /api/users returns 500",
        "Add POST /v1/orders",
        "GET /users/42",
        "file: the plan",
    ] {
        adds(
            &mut talk,
            &task,
            json!([{ "target": PAGE, "title": title }]),
        );
        let kept = served.person().state();
        let kept = &kept.tasks[&person::task(&task)].referred[0];
        assert_eq!(kept.title.as_deref(), Some(title));
    }
}

#[test]
fn the_reason_a_task_was_dropped_is_never_the_link_of_a_reference() {
    let served = Served::new();
    let mut talk = served.connect();
    let task = made(&mut talk, json!({ "title": "Buy a piano" }));
    served.person().refers(
        person::task(&task),
        Asked {
            target: Some(PAGE.into()),
            ..Asked::default()
        },
    );
    served.person().drops(person::task(&task));

    let said = talk.call("workspace_read", json!({ "task": task }));

    assert!(!said.to_string().contains(PAGE), "{said}");
}

#[test]
fn the_trail_of_a_mother_does_not_name_a_part_the_person_hid() {
    let served = Served::new();
    let mut talk = served.connect();
    let whole = made(
        &mut talk,
        json!({ "title": "The house", "parts": [{ "title": "Surprise party" }] }),
    );
    let part = served.person().id_of("Surprise party");
    served.person().hides(part);

    let said = talk.call("workspace_read", json!({ "task": whole, "view": "trail" }));

    assert!(!said.to_string().contains("Surprise party"), "{said}");
}
