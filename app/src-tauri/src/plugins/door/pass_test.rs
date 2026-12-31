use serde_json::{Value, json};
use tisty_core::model::FolderId;

use super::testing::pass;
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
fn a_call_that_never_looked_whether_a_document_is_put_away_ends_with_what_spared_it() {
    let folder = ulid::Ulid::generate();
    let pass = pass(&opened(&[all(DOCS), all(LOCKED)]), CALL);
    assert!(pass.doc_within(&State::default(), &doc_in(folder), DOCS));
    assert!(!stands_with(&pass, &[all(DOCS)]));
}

#[test]
fn a_site_taken_back_ends_the_call_that_used_it_though_the_permission_stays() {
    let pass = pass(
        &opened(&[all(DOCS), hosts(&["a.example.com", "b.example.com"])]),
        CALL,
    );
    assert!(pass.site(NETWORK, "a.example.com"));
    assert!(!pass.site(NETWORK, "c.example.com"));

    assert!(stands_with(&pass, &[all(DOCS), hosts(&["a.example.com"])]));
    assert!(!stands_with(&pass, &[all(DOCS), hosts(&["b.example.com"])]));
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
fn nothing_is_let_in_without_what_opens_it() {
    let method = Method::named(CALL).unwrap();
    let refused = let_in(holding(&[all(TASKS)]), method).err();
    assert!(matches!(refused, Some(Refused::Lacks(_))));
}
