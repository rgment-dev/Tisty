use serde_json::{Value, json};

use crate::plugins::kept::mirrors::here::tests::{EVERY, Room, holding, of_docs};
use tisty_core::api::syncing::mirror::Pause;
use tisty_plugin::record::Installed;

use super::*;
use crate::plugins::kept::synced::whose;

fn asked(said: Value) -> MirrorRun {
    serde_json::from_value(said).unwrap()
}

/// What the plugin is told of a round, by what it asked.
fn runs(room: &mut Room, record: &Installed, said: Value) -> MirrorRan {
    let looked = Looked::of(&room.session);
    let args = asked(said);
    let only = names(&looked, record, &args).unwrap();
    room.book.keep(&looked.home()).unwrap();
    let before = room.on(|on| Before::of(on, looked, record)).unwrap();
    let stood = room.rounds(record);
    room.on(|on| before.told(on, record, (&args, only), &stood))
}

fn set(uses: &[&str]) -> (Room, String) {
    let mut room = Room::new();
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    room.gives("notes", &at, uses);
    let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
    room.keeps(&holding(EVERY), union);
    (room, doc)
}

#[test]
fn it_tells_what_the_round_did_and_nothing_once_all_is_in_step() {
    let (mut room, doc) = set(&["out", "read"]);
    let record = holding(&["mirror.out", "docs.read", "files.read"]);
    let told = runs(&mut room, &record, json!({}));
    assert_eq!((told.answer, told.more), (Outcome::Done, false));
    let made = json!([{
        "of": { "doc": doc }, "to": { "place": "notes", "file": "Trip.md" }, "does": "create",
    }]);
    assert_eq!(json!(told.changes), made);
    let file = room.away.path().join("notes").join("Trip.md");
    assert!(file.exists());
    let told = runs(&mut room, &record, json!({ "mirror": "notes" }));
    assert_eq!((told.answer, told.changes.len()), (Outcome::Done, 0));

    std::fs::write(&file, "theirs\n").unwrap();
    let told = runs(&mut room, &record, json!({ "of": { "doc": doc } }));
    assert_eq!(told.answer, Outcome::Waiting);
    assert_eq!(json!(told.changes[0].does), json!("wait"));
    let other = room.doc("Other");
    let told = runs(&mut room, &record, json!({ "of": { "doc": other } }));
    assert_eq!((told.answer, told.changes.len()), (Outcome::Done, 0));
}

#[test]
fn what_stands_still_is_not_moved_by_asking_for_a_round() {
    let record = holding(&["mirror.out", "docs.read", "files.read"]);
    for by_person in [true, false] {
        let (mut room, _) = set(&["out", "read"]);
        let all = Pause {
            mirror: mirror_of(&whose(&record), "notes"),
            doc: None,
            place: None,
        };
        match by_person {
            true => room.book.pause(all, true),
            false => room.book.pause_aside(all, true),
        }
        for _ in 0..2 {
            let told = runs(&mut room, &record, json!({}));
            assert_eq!(told.answer, Outcome::Waiting);
        }
        assert!(!room.away.path().join("notes").join("Trip.md").exists());
    }
}

#[test]
fn what_waits_for_a_yes_goes_on_waiting_and_is_told_so() {
    let mut room = Room::new();
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    room.gives("notes", &at, &["out", "read"]);
    let mut union = of_docs(&room, &[&doc], "{title}.md", (true, false));
    union["asks"] = json!({ "out": true, "back": false });
    let record = holding(&["mirror.out", "docs.read", "files.read"]);
    room.keeps(&record, union);
    for _ in 0..2 {
        let told = runs(&mut room, &record, json!({}));
        assert_eq!(told.answer, Outcome::Waiting);
        assert_eq!(json!(told.changes[0].does), json!("wait"));
        assert!(!at.join("Trip.md").exists());
    }
}

#[test]
fn what_no_round_may_look_at_waits_and_is_not_told_as_done() {
    let record = holding(&["mirror.out", "docs.read", "files.read"]);
    let (mut room, doc) = set(&["out", "read"]);
    let looked = Looked::of(&room.session);
    let args = asked(json!({}));
    let before = room.on(|on| Before::of(on, looked, &record)).unwrap();
    // As when all of its mirror stands still, no file of it is among those told.
    let told = room.on(|on| before.told(on, &record, (&args, None), &[]));
    assert_eq!(told.answer, Outcome::Waiting);

    let name = mirror_of(&whose(&record), "notes");
    room.book.grant(&name, None);
    for said in [json!({}), json!({ "of": { "doc": doc } })] {
        let told = runs(&mut room, &record, said);
        assert_eq!((told.answer, told.changes.len()), (Outcome::Waiting, 0));
    }
}

#[test]
fn who_may_no_longer_read_is_not_told_which_documents_a_filter_takes() {
    let told = |tag: &str| {
        let mut room = Room::new();
        let doc = room.writes("# Trip\n\n#salary\n");
        let at = room.folder("notes");
        room.gives("notes", &at, &["out"]);
        let mut union = of_docs(&room, &[&doc], "{id}.md", (true, false));
        union["of"] = json!({ "tags": [tag] });
        room.keeps(&holding(EVERY), union);
        let less = holding(&["mirror.out"]);
        let one = runs(&mut room, &less, json!({ "of": { "doc": doc } }));
        let all = runs(&mut room, &less, json!({}));
        for told in [&one, &all] {
            assert_eq!((told.answer, told.changes.len()), (Outcome::Waiting, 0));
        }
        (json!(one), json!(all))
    };
    assert_eq!(told("salary"), told("none"));
}

#[test]
fn who_only_writes_there_is_told_the_same_whatever_the_round_did() {
    for less in [&["mirror.out"][..], &["mirror.out", "docs.read"]] {
        let said = |words: Option<&str>| {
            let (mut room, doc) = set(&["out"]);
            if let Some(words) = words {
                let at = room.away.path().join("notes").join("Trip.md");
                std::fs::write(at, words).unwrap();
            }
            let told = runs(&mut room, &holding(less), json!({}));
            assert_eq!(told.answer, Outcome::Waiting);
            json!(told.changes).to_string().replace(&doc, "doc")
        };
        assert_eq!(said(None), said(Some("theirs\n")));
        assert_eq!(said(None), said(Some("# Trip\n")));
    }
}

#[test]
fn what_is_not_there_is_missing_and_only_a_document_is_named_alone() {
    let (room, doc) = set(&["out"]);
    let looked = Looked::of(&room.session);
    let why = |said| {
        names(&looked, &holding(EVERY), &asked(said))
            .unwrap_err()
            .why
    };
    assert_eq!(why(json!({ "mirror": "other" })), Refused::Missing);
    assert_eq!(why(json!({ "of": { "doc": "none" } })), Refused::Missing);
    let folder = json!({ "of": { "folder": ulid::Ulid::generate().to_string() } });
    assert_eq!(why(folder), Refused::Invalid);
    let unseen = names(
        &looked,
        &holding(&["docs.read"]),
        &asked(json!({ "of": { "doc": doc } })),
    );
    assert_eq!(unseen.unwrap_err().why, Refused::Missing);
}

#[test]
fn what_the_person_left_out_of_this_computer_waits_for_nothing() {
    let mut room = Room::new();
    let doc = room.doc("Trip");
    let record = holding(&["mirror.out", "docs.read", "files.read"]);
    let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
    room.keeps(&record, union);
    room.book.ungrant_all(&whose(&record));
    assert_eq!(runs(&mut room, &record, json!({})).answer, Outcome::Waiting);

    room.book
        .leave_out(&mirror_of(&whose(&record), "notes"), "notes");
    assert_ne!(runs(&mut room, &record, json!({})).answer, Outcome::Waiting);
}
