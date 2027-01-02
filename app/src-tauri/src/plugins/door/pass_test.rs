use serde_json::{Value, json};
use tisty_core::model::FolderId;

use super::testing::{pass, stands_without, talked};
use super::*;

const DOCS: &str = "docs.read";
const TASKS: &str = "tasks.read";
const NETWORK: &str = "network.fetch";
const OPENS: &str = "activity.read";
const CALL: &str = "activity.get";

fn holding(granted: &[Value]) -> Installed {
    let record = json!({
        "id": "kanban-board", "name": "Kanban", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "reviewed", "declared": granted, "granted": granted,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

fn all(id: &str) -> Value {
    json!({ "id": id, "required": false, "reach": "everything" })
}

fn within(id: &str, folder: FolderId) -> Value {
    json!({ "id": id, "required": false, "reach": "everything", "within": folder.to_string() })
}

fn hosts(all: &[&str]) -> Value {
    json!({ "id": NETWORK, "required": false, "reach": { "hosts": all } })
}

fn doc_in(folder: FolderId) -> Kept {
    let kept = json!({
        "id": ulid::Ulid::generate().to_string(), "file": "dev_a-1", "order": "a0",
        "folder": folder.to_string(),
    });
    serde_json::from_value(kept).unwrap()
}

fn opened(also: &[Value]) -> Installed {
    holding(&[&[all(OPENS)], also].concat())
}

fn stands_with(pass: &Pass, also: &[Value]) -> bool {
    let approved = Approved::default();
    assert!(approved.open(opened(also)));
    pass.stands(&approved)
}

#[test]
fn a_call_ends_with_a_permission_it_used_and_not_with_one_it_did_not() {
    let pass = pass(&opened(&[all(DOCS), all(TASKS), all("links.read")]), CALL);
    assert!(pass.holds(TASKS));
    assert!(!pass.holds("store.own"));

    assert!(stands_with(&pass, &[all(DOCS), all(TASKS)]));
    assert!(!stands_with(&pass, &[all(DOCS), all("links.read")]));
}

#[test]
fn a_call_ends_with_what_opened_it_and_with_its_plugin() {
    let pass = pass(&opened(&[all(DOCS), all(TASKS)]), CALL);
    let approved = Approved::default();
    assert!(!pass.stands(&approved));
    assert!(approved.open(holding(&[all(DOCS), all(TASKS)])));
    assert!(!pass.stands(&approved));

    let mut other = opened(&[all(DOCS), all(TASKS)]);
    other.print = "def".to_owned();
    assert!(approved.open(other));
    assert!(!pass.stands(&approved));
}

#[test]
fn a_folder_taken_back_ends_the_call_that_read_there_though_the_permission_stays() {
    let (read, other) = (ulid::Ulid::generate(), ulid::Ulid::generate());
    let record = opened(&[within(DOCS, read), within(DOCS, other)]);
    let state = State::default();

    let asked = pass(&record, CALL);
    assert!(asked.doc_within(&state, &doc_in(read), DOCS));
    assert!(!asked.doc_within(&state, &doc_in(ulid::Ulid::generate()), DOCS));
    assert!(stands_with(&asked, &[within(DOCS, read)]));
    assert!(!stands_with(&asked, &[within(DOCS, other)]));

    let never_asked = pass(&record, CALL);
    assert!(stands_with(&never_asked, &[within(DOCS, other)]));
}

#[test]
fn a_permission_narrowed_to_a_folder_ends_the_call_that_leaned_on_all_of_it() {
    let folder = ulid::Ulid::generate();
    let record = opened(&[all(DOCS), within(TASKS, folder)]);
    let asked = pass(&record, CALL);
    assert!(asked.holds_whole(DOCS));
    assert!(!asked.holds_whole(TASKS));
    assert!(stands_with(&asked, &[all(DOCS)]));
    assert!(!stands_with(&asked, &[within(DOCS, folder)]));
}

#[test]
fn the_folder_of_assistants_taken_back_ends_the_call_that_opened_it() {
    let agents = json!({ "id": DOCS, "required": false, "reach": { "root": "agents" } });
    let asked = pass(&opened(&[all(DOCS), agents.clone()]), CALL);
    assert!(asked.holds_root(DOCS, Root::Agents));
    assert!(stands_with(&asked, &[agents]));
    assert!(!stands_with(&asked, &[all(DOCS)]));
}

#[test]
fn a_call_that_never_looked_whether_a_document_is_put_away_ends_with_what_spared_it() {
    let folder = ulid::Ulid::generate();
    let pass = pass(&opened(&[all(DOCS), all(LOCKED)]), CALL);
    assert!(pass.doc_within(&State::default(), &doc_in(folder), DOCS));
    assert!(!stands_with(&pass, &[all(DOCS)]));
}

#[test]
fn who_looks_at_everything_in_sight_ends_with_any_of_what_it_saw_by_and_with_nothing_else() {
    let (read, other) = (ulid::Ulid::generate(), ulid::Ulid::generate());
    let record = opened(&[
        within(DOCS, read),
        within(DOCS, other),
        all(TASKS),
        all(NETWORK),
    ]);
    let looked = pass(&record, CALL);
    assert!(!looked.sees(&State::default(), Path::new("docs"))(
        "dev_a-1"
    ));
    assert!(stands_with(
        &looked,
        &[within(DOCS, read), within(DOCS, other), all(TASKS)]
    ));
    assert!(!stands_with(
        &looked,
        &[within(DOCS, read), all(TASKS), all(NETWORK)]
    ));
    assert!(!stands_with(
        &looked,
        &[within(DOCS, read), within(DOCS, other), all(NETWORK)]
    ));

    let never_looked = pass(&record, CALL);
    assert!(stands_with(&never_looked, &[all(NETWORK)]));
}

#[test]
fn a_list_taken_back_ends_the_call_that_named_a_task_of_it_and_no_other_does() {
    let (named, other) = (ulid::Ulid::generate(), ulid::Ulid::generate());
    let record = opened(&[all(DOCS), within(TASKS, named), within(TASKS, other)]);
    let task = |list| tisty_core::Task {
        list: Some(list),
        ..tisty_core::Task::new(ulid::Ulid::generate(), "Buy bread", "a0")
    };
    let pass = pass(&record, CALL);
    assert!(pass.names_task(&task(named)));
    assert!(!pass.names_task(&task(ulid::Ulid::generate())));
    assert!(stands_with(&pass, &[all(DOCS), within(TASKS, named)]));
    assert!(!stands_with(&pass, &[all(DOCS), within(TASKS, other)]));
}

#[test]
fn a_list_it_changes_taken_back_ends_the_call_though_it_still_reads_it() {
    let list = ulid::Ulid::generate();
    let writes = || within("tasks.change", list);
    let record = opened(&[all(TASKS), writes()]);
    let pass = pass(&record, CALL);
    assert!(pass.reaches_tasks("tasks.change", Some(list)));
    assert!(!pass.reaches_tasks("tasks.change", None));
    assert!(stands_with(&pass, &[writes()]));
    assert!(!stands_with(&pass, &[all(TASKS)]));
}

#[test]
fn a_call_on_what_it_keeps_ends_with_any_part_it_had_and_with_nothing_else() {
    let (own, synced) = (all("store.own"), all("store.synced"));
    let pass = pass(
        &opened(&[all(DOCS), all(TASKS), own.clone(), synced.clone()]),
        CALL,
    );
    pass.store();
    assert!(stands_with(
        &pass,
        &[all(DOCS), own.clone(), synced.clone()]
    ));
    assert!(!stands_with(&pass, &[all(DOCS), all(TASKS), own]));
    assert!(!stands_with(&pass, &[all(DOCS), all(TASKS), synced]));
}

#[test]
fn a_program_taken_back_ends_the_call_that_looked_for_it_and_no_other_does() {
    let programs = |all: &[&str]| json!({ "id": "device.programs", "required": false, "reach": { "hosts": all } });
    let pass = pass(&opened(&[all(DOCS), programs(&["git", "node"])]), CALL);
    assert!(pass.finds("git"));
    assert!(!pass.finds("python"));
    assert!(stands_with(&pass, &[all(DOCS), programs(&["git"])]));
    assert!(!stands_with(&pass, &[all(DOCS), programs(&["node"])]));
}

#[test]
fn a_site_taken_back_ends_the_call_told_of_it_though_the_permission_stays() {
    let both = hosts(&["a.example.com", "b.example.com"]);
    let record = opened(&[all(DOCS), both.clone()]);
    let told = pass(&record, CALL);
    assert_eq!(told.sites(), ["a.example.com", "b.example.com"]);
    assert!(stands_with(&told, &[both]));
    assert!(!stands_with(&told, &[all(DOCS), hosts(&["a.example.com"])]));

    let never_told = pass(&record, CALL);
    assert!(stands_with(&never_told, &[hosts(&["a.example.com"])]));
}

#[test]
fn a_site_at_home_or_no_site_at_all_is_not_told_though_the_record_has_it() {
    let written = hosts(&["a.example.com", "nas.local", "not a site"]);
    let pass = pass(&opened(&[written]), CALL);
    assert_eq!(pass.sites(), ["a.example.com"]);
}

#[test]
fn a_service_taken_back_ends_the_call_that_signs_in_to_it_and_no_other_does() {
    let line = |host: &str| format!("https://{host}/authorize https://{host}/token {host}");
    let services = |all: &[&str]| {
        let lines: Vec<_> = all.iter().map(|host| line(host)).collect();
        json!({ "id": SIGN_IN, "required": false, "reach": { "hosts": lines } })
    };
    let at = |host: &str| Url::parse(&format!("https://{host}/authorize")).unwrap();
    let mut record = opened(&[services(&["a.example.com", "b.example.com"])]);
    let pass = pass(&record, CALL);
    let one = pass.service(&at("a.example.com")).unwrap().unwrap();
    assert_eq!(one.hosts, ["a.example.com"]);
    assert_eq!(pass.service(&at("c.example.com")), Ok(None));
    assert!(stands_with(&pass, &[services(&["a.example.com"])]));
    assert!(!stands_with(&pass, &[services(&["b.example.com"])]));

    record.granted.retain(|one| one.id != SIGN_IN);
    let off = super::testing::pass(&record, CALL);
    let refused = off.service(&at("a.example.com"));
    assert_eq!(refused, Err(off.lacks(SIGN_IN)));
}

#[test]
fn who_takes_the_whole_record_ends_with_anything_taken_back() {
    let pass = pass(&opened(&[all(DOCS), all(TASKS)]), CALL);
    assert!(stands_with(&pass, &[all(DOCS)]));
    pass.whole();
    assert!(!stands_with(&pass, &[all(DOCS)]));
    assert!(stands_with(
        &pass,
        &[all(DOCS), all(TASKS), all("links.read")]
    ));
}

#[test]
fn a_call_asked_apart_leans_on_the_leave_to_ask_only_where_it_talked() {
    const RUNS: &str = "processes.run";
    let room = tempfile::tempdir().unwrap();
    let mut record = holding(&[all(RUNS), all(CONFIRMED), all(DOCS)]);
    for (id, talks) in [("apart-and-talked", true), ("apart-and-quiet", false)] {
        record.id = id.to_owned();
        let session = talked(room.path(), "apart-and-talked");
        let pass = let_in(record.clone(), Method::ProcessesRun).unwrap();

        assert_eq!(pass.asked_apart(&session), Ok(talks));

        assert_eq!(stands_without(&pass, CONFIRMED), !talks);
        assert!(!stands_without(&pass, RUNS));
        assert!(stands_without(&pass, DOCS));
    }
    record.id = "apart-and-talked".to_owned();
    record.granted.retain(|one| one.id != CONFIRMED);
    let shut = let_in(record, Method::ProcessesRun).unwrap();
    let refused = shut.asked_apart(&talked(room.path(), "apart-and-talked"));
    assert_eq!(refused, Err(shut.lacks(CONFIRMED)));
}

#[test]
fn nothing_is_let_in_without_what_opens_it() {
    let method = Method::named(CALL).unwrap();
    let refused = let_in(holding(&[all(TASKS)]), method).err();
    assert!(matches!(refused, Some(Refused::Lacks(_))));
}

#[test]
fn a_yes_given_once_the_call_ended_lets_out_only_what_the_plugin_may_let_out_by_then() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = tisty_core::Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    std::fs::create_dir_all(paths.docs()).unwrap();
    let session = Mutex::new(Session::at(paths.clone()).unwrap());
    let approved = Approved::default();
    let with = |id: &str, also: &[&str]| {
        let also: Vec<Value> = also.iter().map(|one| all(one)).collect();
        let mut record = holding(&[&[all("files.watch"), all("mirror.obeyed")], &*also].concat());
        record.id = id.to_owned();
        approved.open(record.clone());
        record
    };
    let anew = |asked: &Pass| asked.anew(&approved, &session).map(drop);

    let quiet = pass(&with("never-talked-yet", &[DOCS]), "files.setAside");
    with("never-talked-yet", &[]);
    assert_eq!(anew(&quiet), Ok(()));
    crate::plugins::kept::talked::keep(&paths.private(), "never-talked-yet").unwrap();
    assert!(anew(&quiet).is_err());

    crate::plugins::kept::talked::keep(&paths.private(), "talked-before").unwrap();
    let asks = pass(&with("talked-before", &[CONFIRMED]), "files.setAside");
    assert_eq!(anew(&asks), Ok(()));
    with("talked-before", &[]);
    assert!(anew(&asks).is_err());
}

#[test]
fn where_a_document_was_is_leaned_on_only_when_it_was_within_reach() {
    let (mine, other) = (FolderId::generate(), FolderId::generate());
    let granted = [within(DOCS, mine), all(TASKS)];
    let pass = pass(&opened(&granted), CALL);
    let then = State::default();
    assert!(!pass.reached_then(&then, &doc_in(other), DOCS));
    assert!(stands_with(&pass, &[all(TASKS)]));
    assert!(pass.reached_then(&then, &doc_in(mine), DOCS));
    assert!(stands_with(&pass, &[within(DOCS, mine)]));
    assert!(!stands_with(&pass, &[all(TASKS)]));
}
