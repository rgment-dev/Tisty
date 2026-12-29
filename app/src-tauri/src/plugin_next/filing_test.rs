use std::sync::Mutex;

use serde_json::json;
use tisty_core::event::{DocAdd, FolderAdd};
use tisty_core::{Op, Paths};
use tisty_plugin::record::Installed;
use ulid::Ulid;

use super::*;
use crate::housed::Housed;
use crate::{Session, held};

pub struct Room {
    pub session: Housed<Mutex<Session>>,
}

pub fn room() -> Room {
    let session = Housed::new(|at| {
        let paths = Paths::new(at.join("data"), at.join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        Mutex::new(Session::at(paths).unwrap())
    });
    Room { session }
}

impl Room {
    pub fn doc_in(&self, body: &str, folder: Option<Ulid>) -> (Ulid, String) {
        let mut now = held(&self.session);
        let made =
            tisty_core::docs::create(&now.paths.docs(), &now.config.device_id, body).unwrap();
        let id = Ulid::generate();
        let d = DocAdd {
            file: made.id.clone(),
            order: made.id.clone(),
            folder,
            said: Some(Said::of(body)),
            ..Default::default()
        };
        now.commit(Op::DocAdd { id, d }).unwrap();
        (id, made.id)
    }

    pub fn doc(&self, body: &str) -> String {
        self.doc_in(body, None).1
    }

    pub fn folder_in(&self, name: &str, parent: Option<Ulid>) -> Ulid {
        let id = Ulid::generate();
        let d = FolderAdd {
            name: name.into(),
            order: "a0".into(),
            parent,
            icon: None,
            color: None,
            computer: None,
        };
        self.does(Op::FolderAdd { id, d });
        id
    }

    pub fn does(&self, op: Op) {
        held(&self.session).commit(op).unwrap();
    }

    pub fn body(&self, file: &str) -> String {
        docs::read(&held(&self.session).paths.docs(), file).unwrap()
    }

    fn sets(&self, who: &Installed, args: Value) -> Result<Vec<Rewritten>, Fault> {
        let DocsSetFields { items, r#try } = read(&args).unwrap();
        let items: Vec<FieldsOf> = items.into_iter().collect();
        fielded(&self.session, who, &items, r#try.0 == Some(true), &|| false)
    }

    fn sets_one(&self, who: &Installed, file: &str, mut item: Value) -> Result<String, Fault> {
        item["id"] = json!(file);
        self.sets(who, json!({ "items": [item] }))?;
        Ok(self.body(file))
    }
}

pub fn holding(reach: &Value, others: &[&str]) -> Installed {
    let mut held = vec![json!({ "id": OPENS, "required": false, "reach": reach })];
    held.extend(
        others
            .iter()
            .map(|id| json!({ "id": id, "required": false, "reach": "everything" })),
    );
    let record = json!({
        "id": "kanban-board", "name": "Kanban", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "loose", "declared": held, "granted": held,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

pub fn organizer() -> Installed {
    holding(&json!("everything"), &[])
}

pub fn within(folder: Ulid) -> Installed {
    holding(&json!({ "folder": folder.to_string() }), &[])
}

fn wrong(fault: &Fault) -> Option<String> {
    let data = fault.data.as_ref()?;
    Some(data["field"].as_str()?.to_owned())
}

const TRIP: &str = "---\ntitle: Trip\nstatus: draft\n---\n\n# Trip\n\nWords with #rome.\n";

#[test]
fn a_field_and_a_tag_change_and_the_words_stay_byte_for_byte() {
    let room = room();
    let file = room.doc(TRIP);
    let item = json!({ "fields": { "status": "ready", "title": null, "days": 3, "open": true, "who": ["Ana", "a, b"] }, "addTags": ["trip", "rome"] });

    let whole = room.sets_one(&organizer(), &file, item).unwrap();

    assert_eq!(
        whole,
        "---\nstatus: ready\ndays: 3\nopen: true\nwho:\n  - Ana\n  - 'a, b'\ntags:\n  - trip\n---\n\n# Trip\n\nWords with #rome.\n"
            .replace("'a, b'", "\"a, b\"")
    );
    let now = held(&room.session);
    let kept = now.state.docs.values().next().unwrap();
    let tags: Vec<&str> = kept.tags.iter().map(|one| one.as_str()).collect();
    assert_eq!(tags.len(), 2, "{tags:?}");
}

#[test]
fn a_tag_is_taken_off_the_header_and_one_written_in_the_words_is_told_and_left() {
    let room = room();
    let file = room.doc("---\ntags: [a, b]\n---\n\nWords with #rome.\n");
    let who = organizer();
    let whole = room
        .sets_one(&who, &file, json!({ "removeTags": ["a"] }))
        .unwrap();
    assert_eq!(whole, "---\ntags:\n  - b\n---\n\nWords with #rome.\n");

    let fault = room
        .sets_one(&who, &file, json!({ "removeTags": ["rome"] }))
        .unwrap_err();
    assert_eq!(wrong(&fault).as_deref(), Some("removeTags"));
    assert_eq!(room.body(&file), whole);
    let bare = room
        .sets_one(&who, &file, json!({ "removeTags": ["b"] }))
        .unwrap();
    assert_eq!(bare, "Words with #rome.\n");
}

#[test]
fn what_says_what_a_document_is_is_never_a_plugins_to_change() {
    let room = room();
    let file = room.doc(TRIP);
    for name in [
        "kind",
        "Kind",
        "agent",
        "diary",
        "brainstorm",
        "view",
        "tags",
    ] {
        for said in [json!("on"), json!(null)] {
            let item = json!({ "fields": { name: said } });
            let fault = room.sets_one(&organizer(), &file, item).unwrap_err();
            assert_eq!(wrong(&fault).as_deref(), Some(name));
        }
    }
    assert_eq!(room.body(&file), TRIP);
    for kind in [
        "---\nview: notes\n---\n",
        "> [!IDEA] 2026-12-26 10:11\n> x\n",
    ] {
        let notes = room.doc(kind);
        let _ = room.sets_one(&organizer(), &notes, json!({ "fields": { "x": "y" } }));
        let body = room.body(&notes);
        assert_eq!(front::noted(&body), front::noted(kind), "{body}");
    }
}

#[test]
fn a_header_that_would_no_longer_be_read_is_refused_and_not_written() {
    let room = room();
    let file = room.doc(TRIP);
    let fault = room
        .sets_one(
            &organizer(),
            &file,
            json!({ "fields": { "note": "x".repeat(900) } }),
        )
        .unwrap_err();
    assert_eq!(wrong(&fault).as_deref(), Some("fields"));
    assert_eq!(room.body(&file), TRIP);
}

#[test]
fn the_header_the_words_begin_with_changes_alone_and_is_never_made() {
    let room = room();
    let two = "---\ntitle: Trip\n---\n\n---\nname: trip\ndescription: Old\n---\n\nWords.\n";
    let file = room.doc(two);
    let item =
        json!({ "header": "words", "fields": { "description": "What it does: all, at once" } });
    let whole = room.sets_one(&organizer(), &file, item.clone()).unwrap();
    let wanted = two.replace(
        "description: Old",
        "description: \"What it does: all, at once\"",
    );
    assert_eq!(whole, wanted);

    let one = room.doc(TRIP);
    let fault = room.sets_one(&organizer(), &one, item).unwrap_err();
    assert_eq!(wrong(&fault).as_deref(), Some("header"));
    assert_eq!(room.body(&one), TRIP);
}

#[test]
fn all_of_them_change_or_none_and_a_try_writes_nothing() {
    let room = room();
    let who = organizer();
    let (one, two) = (room.doc(TRIP), room.doc("Two.\n"));
    let set = |second: Value| json!({ "items": [{ "id": one, "fields": { "a": "1" } }, second] });
    let gone = room.sets(&who, set(json!({ "id": "none-0001" })));
    assert_eq!(gone.unwrap_err().why, Refused::Missing);
    let stale = json!({ "id": two, "print": "old", "fields": { "a": "1" } });
    let fault = room.sets(&who, set(stale)).unwrap_err();
    assert_eq!(fault.why, Refused::Changed);
    assert_eq!(fault.data.unwrap()["print"], docs::print_of_text("Two.\n"));
    let twice = room.sets(&who, set(json!({ "id": one, "fields": { "b": "2" } })));
    assert_eq!(wrong(&twice.unwrap_err()).as_deref(), Some("items"));
    let mut tried = set(json!({ "id": two, "fields": { "a": "x" } }));
    tried["try"] = json!(true);
    assert_eq!(room.sets(&who, tried).unwrap().len(), 2);
    assert_eq!(
        (room.body(&one), room.body(&two)),
        (TRIP.into(), "Two.\n".into())
    );

    let done = room
        .sets(&who, set(json!({ "id": two, "fields": { "a": "x" } })))
        .unwrap();
    assert!(done.iter().all(Rewritten::changed));
    assert_eq!(room.body(&two), "---\na: x\n---\nTwo.\n");
    let wrote = tisty_core::store::read_all(held(&room.session).paths.store()).unwrap();
    let last = wrote
        .iter()
        .rev()
        .find(|one| matches!(one.op, Op::DocSaid { .. }));
    assert!(
        last.is_some_and(|one| one.via.is_some()),
        "signed by nobody"
    );
}

#[test]
fn undoing_brings_back_every_text_and_none_when_one_changed_since() {
    let room = room();
    let who = organizer();
    let (one, two) = (room.doc(TRIP), room.doc("Two.\n"));
    let args = json!({ "items": [
        { "id": one, "fields": { "a": "1" } }, { "id": two, "fields": { "a": "1" } },
    ] });
    let done = room.sets(&who, args.clone()).unwrap();
    assert_eq!(many::undone(&room.session, &done).unwrap().len(), 2);
    assert_eq!(
        (room.body(&one), room.body(&two)),
        (TRIP.into(), "Two.\n".into())
    );

    let done = room.sets(&who, args).unwrap();
    let since = room
        .sets_one(&who, &two, json!({ "fields": { "b": "2" } }))
        .unwrap();
    let why = many::undone(&room.session, &done).unwrap_err();
    assert_eq!(why.code, "undoChanged");
    assert_eq!(room.body(&two), since);
    assert!(room.body(&one).contains("a: \"1\""));
}

#[test]
fn a_document_out_of_reach_locked_or_of_an_assistant_is_never_changed() {
    let room = room();
    let folder = room.folder_in("Trips", None);
    let loose = room.doc(TRIP);
    let item = || json!({ "fields": { "a": "1" } });
    let fault = room.sets_one(&within(folder), &loose, item()).unwrap_err();
    assert_eq!(fault.why, Refused::Missing);
    let (_, inside) = room.doc_in(TRIP, Some(folder));
    assert!(room.sets_one(&within(folder), &inside, item()).is_ok());
    let reader = holding(&json!("everything"), &[]);
    let (id, shut) = room.doc_in(TRIP, None);
    room.does(Op::DocLock { id });
    assert!(room.sets_one(&reader, &shut, item()).is_err());
    let unlocks = holding(&json!("everything"), &["docs.locked"]);
    let fault = room.sets_one(&unlocks, &shut, item()).unwrap_err();
    assert_eq!(fault.why, Refused::Locked);
    assert_eq!(room.body(&shut), TRIP);
    let card = room.doc("---\nagent: claude/rule/x\n---\n\nbe kind\n");
    let fault = room.sets_one(&organizer(), &card, item()).unwrap_err();
    assert_eq!(fault.why, Refused::Unfit);
}
