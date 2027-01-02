use std::collections::BTreeSet;

use super::*;
use crate::awaiting::{Asked, Became};
use crate::paths::Paths;

fn desk() -> (tempfile::TempDir, Shelf) {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::new(dir.path().join("data"), dir.path().join("config"));
    let shelf = Shelf::of(&paths);
    (dir, shelf)
}

fn by(plugin: &str) -> Whose {
    Whose {
        plugin: plugin.into(),
        loose: false,
    }
}

fn over(ids: &[DocId]) -> BTreeMap<DocId, String> {
    ids.iter().map(|id| (*id, "said".to_owned())).collect()
}

fn calling<'a>(by: &'a Whose, args: &'a str, docs: &'a BTreeMap<DocId, String>) -> Calling<'a> {
    Calling {
        by,
        method: "docs.setFields",
        args,
        docs,
        folder: None,
        title: "Style",
        at: Timestamp::UNIX_EPOCH,
    }
}

fn left(shelf: &Shelf, asked: &Calling<'_>) -> Ulid {
    match shelf.leave(asked).unwrap() {
        Proposed::As(id) => id,
        other => panic!("not kept: {other:?}"),
    }
}

#[test]
fn a_call_waits_as_it_came_and_is_never_words_to_land() {
    let (_dir, shelf) = desk();
    let (me, docs) = (by("acme"), over(&[Ulid::generate(), Ulid::generate()]));
    let args = r#"{"items":[{"id":"a"}]}"#;

    let id = left(&shelf, &calling(&me, args, &docs));

    let call = shelf.call(id).unwrap();
    assert_eq!(
        (
            call.method.as_str(),
            shelf.args(&call).as_deref(),
            &call.docs
        ),
        ("docs.setFields", Some(args), &docs)
    );
    assert_eq!(shelf.cards().unwrap(), []);
    assert_eq!(shelf.read(id), None);
    assert_eq!(shelf.became(id, &me).unwrap(), Became::Waits);
}

#[test]
fn the_same_call_again_is_the_one_that_waits_and_keeps_what_its_documents_said_at_first() {
    let (_dir, shelf) = desk();
    let (me, doc) = (by("acme"), Ulid::generate());
    let was = over(&[doc]);
    let first = left(&shelf, &calling(&me, "{}", &was));
    let now = BTreeMap::from([(doc, "says more".to_owned())]);

    assert_eq!(left(&shelf, &calling(&me, "{}", &now)), first);
    assert_eq!(shelf.call(first).unwrap().docs, was);
    let other = Calling {
        method: "docs.move",
        ..calling(&me, "{}", &now)
    };
    assert_ne!(left(&shelf, &other), first);
    assert_ne!(left(&shelf, &calling(&by("other"), "{}", &now)), first);
    assert_eq!(shelf.calls_of(&me).unwrap(), 2);
    assert_eq!(shelf.undecided(&me).unwrap(), 0, "no words among them");
}

#[test]
fn what_one_altered_on_the_disk_asks_for_is_never_told() {
    let (_dir, shelf) = desk();
    let (me, docs) = (by("acme"), over(&[Ulid::generate()]));
    let id = left(&shelf, &calling(&me, "{}", &docs));
    let args = |id| shelf.args(&shelf.call(id).unwrap());
    let at = shelf.at(id, CALL);
    let said = std::fs::read_to_string(&at).unwrap();
    std::fs::write(&at, said.replace("docs.setFields", "docs.create")).unwrap();
    assert_eq!(args(id), None);

    let other = left(&shelf, &calling(&me, "{}", &docs));
    assert_ne!(other, id);
    std::fs::write(shelf.at(other, ARGS), "[]").unwrap();
    assert_eq!(args(other), None);
    assert!(shelf.settle(other, false).unwrap(), "it can still be left");
}

#[test]
fn what_the_yes_was_about_to_leave_is_kept_with_the_call() {
    let (_dir, shelf) = desk();
    let (me, docs) = (by("acme"), over(&[Ulid::generate()]));
    let id = left(&shelf, &calling(&me, "{}", &docs));
    let was = shelf.call(id).unwrap();

    shelf.agree_call(id, "print").unwrap();

    let agreed = Some("print".to_owned());
    assert_eq!(shelf.call(id).unwrap(), Called { agreed, ..was });
    shelf.agree_call(Ulid::generate(), "print").unwrap();
    assert_eq!(shelf.calls().unwrap().len(), 1);
}

#[test]
fn one_let_go_was_neither_taken_nor_left_and_leaves_nothing_on_the_disk() {
    let (_dir, shelf) = desk();
    let (me, docs) = (by("acme"), over(&[Ulid::generate()]));
    let id = left(&shelf, &calling(&me, "{}", &docs));

    assert!(shelf.let_go(id).unwrap());

    assert_eq!(shelf.became(id, &me).unwrap(), Became::Gone);
    assert_eq!(shelf.files().unwrap(), []);
}

#[test]
fn how_it_ended_is_told_to_whose_it_was_and_to_nobody_else() {
    let (_dir, shelf) = desk();
    let (me, docs) = (by("acme"), over(&[Ulid::generate()]));
    for (took, ended) in [(true, Became::Taken), (false, Became::Left)] {
        let id = left(&shelf, &calling(&me, "{}", &docs));
        assert_eq!(shelf.became(id, &by("other")).unwrap(), Became::Gone);
        assert!(!shelf.take_back(id, &by("other")).unwrap());
        assert!(shelf.settle(id, took).unwrap());
        assert_eq!(shelf.call(id), None);
        assert_eq!(shelf.became(id, &me).unwrap(), ended);
    }
    let id = left(&shelf, &calling(&me, "{}", &docs));
    assert!(shelf.take_back(id, &me).unwrap());
    assert_eq!(shelf.became(id, &me).unwrap(), Became::Gone);
}

#[test]
fn it_goes_with_its_plugin_and_with_any_of_its_documents() {
    let (_dir, shelf) = desk();
    let (me, gone, stays) = (by("acme"), Ulid::generate(), Ulid::generate());
    let both = left(&shelf, &calling(&me, "{}", &over(&[stays, gone])));
    let one = left(&shelf, &calling(&me, "[]", &over(&[stays])));
    let theirs = left(&shelf, &calling(&by("other"), "{}", &over(&[stays])));

    let erased = BTreeSet::from([gone]);
    let swept = shelf.swept(Timestamp::now(), |id| erased.contains(&id));
    assert_eq!(swept.unwrap(), 1);
    assert_eq!(shelf.call(both), None);
    assert!(shelf.call(one).is_some());

    assert_eq!(shelf.calls_go(&me).unwrap(), 1);
    assert_eq!(shelf.call(one), None);
    assert!(shelf.call(theirs).is_some());
}

#[test]
fn words_and_calls_share_the_room_of_a_plugin() {
    let (_dir, shelf) = desk();
    let (me, docs) = (by("acme"), over(&[Ulid::generate()]));
    let long = "x".repeat(LONGEST);
    let most = usize::try_from(ROOM).unwrap() / LONGEST;
    for nth in 0..most {
        let args = format!("{nth:02}{}", &long[2..]);
        left(&shelf, &calling(&me, &args, &docs));
    }
    let more = calling(&me, "{}", &docs);
    assert_eq!(shelf.leave(&more).unwrap(), Proposed::Full);
    let words = Asked {
        by: &me,
        of: None,
        text: "# New\n",
        now: None,
        read: None,
        why: None,
        at: Timestamp::UNIX_EPOCH,
    };
    assert_eq!(shelf.propose(&words).unwrap(), Proposed::Full);
    let other = by("other");
    left(&shelf, &calling(&other, "{}", &docs));

    let longer = format!("{long}x");
    let too_long = calling(&other, &longer, &docs);
    assert_eq!(shelf.leave(&too_long).unwrap(), Proposed::TooLong);
}

#[test]
fn something_new_may_wait_before_there_is_a_folder_for_it() {
    let (_dir, shelf) = desk();
    let (me, none) = (by("acme"), BTreeMap::new());
    let id = left(&shelf, &calling(&me, "{}", &none));
    let call = shelf.call(id).unwrap();
    assert!(call.docs.is_empty() && call.folder.is_none());
}

#[test]
fn the_document_a_yes_made_is_told_to_whose_call_it_was() {
    let (_dir, shelf) = desk();
    let (me, made, docs) = (by("acme"), Ulid::generate(), over(&[Ulid::generate()]));
    let id = left(&shelf, &calling(&me, "{}", &docs));
    assert_eq!(shelf.made(id, &me).unwrap(), None);

    assert!(shelf.settle_made(id, made).unwrap());

    assert_eq!(shelf.became(id, &me).unwrap(), Became::Taken);
    assert_eq!(shelf.made(id, &me).unwrap(), Some(made));
    assert_eq!(shelf.made(id, &by("other")).unwrap(), None);
}
