use std::sync::Mutex;

use serde_json::json;
use tisty_core::event::{DocAdd, FolderAdd, Said, Tongue};
use tisty_core::{Op, Paths};
use tisty_markdown::front;
use tisty_plugin::record::Installed;
use ulid::Ulid;

use super::*;
use crate::housed::Housed;
use crate::plugins::asking::writing::moving::filed;
use crate::plugins::door::pass::testing::passing;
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
        self.files(who, args).map(|(all, _)| all)
    }

    fn files(&self, who: &Installed, args: Value) -> Result<(Vec<Rewritten>, Moved), Fault> {
        let DocsSetFields { items, r#try, .. } = read(&args).unwrap();
        let items: Vec<FieldsOf> = items.into_iter().collect();
        fielded(
            &self.session,
            &passing(who),
            &items,
            r#try.0 == Some(true),
            &|| false,
        )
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
    let who = holding(&json!("everything"), &["docs.read"]);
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
    assert_eq!(
        many::undone(&room.session, &done, &Moved::default())
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        (room.body(&one), room.body(&two)),
        (TRIP.into(), "Two.\n".into())
    );

    let done = room.sets(&who, args).unwrap();
    let since = room
        .sets_one(&who, &two, json!({ "fields": { "b": "2" } }))
        .unwrap();
    let why = many::undone(&room.session, &done, &Moved::default()).unwrap_err();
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

#[test]
fn a_header_too_long_to_read_keeps_its_tags_and_none_is_made_or_woken() {
    let room = room();
    let who = organizer();
    let long = "x".repeat(600);
    let tagged = format!("---\ndescription: {long}\ntags: [a, b]\n---\nWords.\n");
    let file = room.doc(&tagged);
    for item in [json!({ "removeTags": ["a"] }), json!({ "addTags": ["c"] })] {
        let fault = room.sets_one(&who, &file, item).unwrap_err();
        assert_eq!(fault.why, Refused::Unfit);
    }
    let whole = room.sets_one(&who, &file, json!({ "fields": { "status": "ready" } }));
    assert_eq!(
        whole.unwrap(),
        tagged.replace("b]\n", "b]\nstatus: ready\n")
    );

    let bare = room.doc("Words.\n");
    let fault = room
        .sets_one(&who, &bare, json!({ "fields": { "note": long } }))
        .unwrap_err();
    assert_eq!(wrong(&fault).as_deref(), Some("fields"));
    let notes = room.doc(&format!("---\nnote: {long}\nview: notes\n---\nWords.\n"));
    let fault = room
        .sets_one(&who, &notes, json!({ "fields": { "note": null } }))
        .unwrap_err();
    assert_eq!(fault.why, Refused::Unfit);
    assert!(!front::noted(&room.body(&notes)));
}

#[test]
fn taking_the_first_field_out_never_undoes_the_header_nor_makes_one_of_the_words() {
    let room = room();
    let who = organizer();
    let file = room.doc("---\ntitle: T\n\ntags: [a, b]\nlang: es\n---\nWords.\n");
    let whole = room
        .sets_one(&who, &file, json!({ "fields": { "title": null } }))
        .unwrap();
    assert_eq!(whole, "---\ntags: [a, b]\nlang: es\n---\nWords.\n");

    let two = "---\ntitle: Trip\n---\n\n---\nname: trip\nview: notes\n---\n\nWords.\n";
    let file = room.doc(two);
    let fault = room
        .sets_one(&who, &file, json!({ "fields": { "title": null } }))
        .unwrap_err();
    assert_eq!(wrong(&fault).as_deref(), Some("title"));
    assert_eq!(room.body(&file), two);
}

#[test]
fn undoing_leaves_all_as_they_are_when_one_was_locked_since() {
    let room = room();
    let (first, (id, second)) = (room.doc(TRIP), room.doc_in("Two.\n", None));
    let args = json!({ "items": [
        { "id": first, "fields": { "a": "1" } }, { "id": second, "fields": { "a": "1" } },
    ] });
    let done = room.sets(&organizer(), args).unwrap();
    let left = room.body(&first);
    room.does(Op::DocLock { id });
    assert!(many::undone(&room.session, &done, &Moved::default()).is_err());
    assert_eq!(room.body(&first), left);
    room.does(Op::DocUnlock { id });
    assert!(many::undone(&room.session, &done, &Moved::default()).is_ok());
    assert_eq!(room.body(&first), TRIP);
}

#[test]
fn a_page_and_its_book_change_together_and_come_back_together() {
    let room = room();
    let (up, book) = room.doc_in("Book.\n", None);
    let (id, page) = room.doc_in("---\ntitle: Old\n---\nPage.\n", None);
    let d = tisty_core::event::Filed {
        folder: None,
        page_of: Some(Some(up)),
        order: None,
    };
    room.does(Op::DocMove { id, d });
    let was = format!("# Book\n\n{}\n", tisty_core::refs::card(&page, "Old"));
    std::fs::write(
        docs::resolve(&held(&room.session).paths.docs(), &book).unwrap(),
        &was,
    )
    .unwrap();
    for turned in [false, true] {
        let mut items = vec![
            json!({ "id": page, "fields": { "title": "New" } }),
            json!({ "id": book, "fields": { "status": "ready" } }),
        ];
        if turned {
            items.reverse();
        }
        let done = room.sets(&organizer(), json!({ "items": items })).unwrap();
        assert_eq!(done[usize::from(turned)].file, page);
        let whole = room.body(&book);
        assert!(
            whole.starts_with("---\nstatus: ready\n") && whole.contains("New"),
            "{whole}"
        );
        many::undone(&room.session, &done, &Moved::default()).unwrap();
        assert_eq!(room.body(&book), was);
        assert!(room.body(&page).contains("title: Old"));
    }
}

#[test]
fn a_change_of_nothing_but_the_ends_of_a_line_is_none() {
    let room = room();
    let file = room.doc("---\na: b\r\nc: d\n---\n");
    let done = room.sets(
        &organizer(),
        json!({ "items": [{ "id": file, "fields": { "a": "b" } }] }),
    );
    assert!(!done.unwrap()[0].changed());
    assert_eq!(room.body(&file), "---\na: b\r\nc: d\n---\n");
}

#[test]
fn a_list_of_tags_over_several_lines_keeps_them_when_one_comes_or_goes() {
    let room = room();
    let file = room.doc("---\ntags: [casa,\n  viaje]\n---\nWords.\n");
    let whole = room
        .sets_one(&organizer(), &file, json!({ "addTags": ["trip"] }))
        .unwrap();
    assert_eq!(
        whole,
        "---\ntags:\n  - casa\n  - viaje\n  - trip\n---\nWords.\n"
    );
}

#[test]
fn undoing_goes_on_with_the_rest_when_one_is_back_already() {
    let room = room();
    let (one, two) = (room.doc(TRIP), room.doc("Two.\n"));
    let args = json!({ "items": [
        { "id": one, "fields": { "a": "1" } }, { "id": two, "fields": { "a": "1" } },
    ] });
    let done = room.sets(&organizer(), args).unwrap();
    many::undone(&room.session, &done[..1], &Moved::default()).unwrap();
    assert_eq!(
        many::undone(&room.session, &done, &Moved::default())
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        (room.body(&one), room.body(&two)),
        (TRIP.into(), "Two.\n".into())
    );
}

#[test]
fn what_an_assistant_reads_first_of_a_document_is_not_a_plugins_to_change() {
    let card = "---\nagent: claude/skill/tidy\ndescription: Tidies\n---\n# Tidy\n";
    for asked in [
        json!({"id": "x", "fields": {"description": "other"}}),
        json!({"id": "x", "fields": {"Name": "other"}}),
        json!({"id": "x", "fields": {"agent": "other"}}),
        json!({"id": "x", "fields": {"title": "Tidier"}}),
    ] {
        let asked: FieldsOf = serde_json::from_value(asked).unwrap();
        let refused = changed_in(card, &asked).unwrap_err();
        assert_eq!(refused.why, Refused::Unfit);
        assert_eq!(refused.reason.unwrap().code, SHOWN_FIRST);
    }
    let same = json!({"id": "x", "removeTags": ["home"]});
    let same: FieldsOf = serde_json::from_value(same).unwrap();
    assert_eq!(changed_in(card, &same).unwrap(), card);
    let asked = json!({"id": "x", "fields": {"agent": "claude/rule/CLAUDE.md"}});
    let asked: FieldsOf = serde_json::from_value(asked).unwrap();
    assert_eq!(
        wrong(&changed_in("# Mine\n", &asked).unwrap_err()),
        Some("agent".to_owned())
    );
    let asked = json!({"id": "x", "fields": {"description": "other"}});
    let asked: FieldsOf = serde_json::from_value(asked).unwrap();
    assert!(
        changed_in("# Mine\n", &asked)
            .unwrap()
            .contains("description: other")
    );
}

#[test]
fn a_plugin_holding_only_the_leave_to_add_makes_a_document_and_adds_to_it() {
    use crate::plugins::asking::writing::Hand;
    use crate::plugins::asking::writing::testing::call;
    use tisty_plugin::bridge::Method;

    let held = json!([{ "id": "docs.add", "required": false, "reach": "everything" }]);
    let record = json!({
        "id": "kanban-board", "name": "Kanban", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "loose", "declared": held, "granted": held,
    });
    let who = Installed::read(record.to_string().as_bytes()).unwrap();
    let room = room();
    let does = |method, args: Value| {
        let hand = Hand::default();
        call(&room.session, &who, method, &args, &hand, &|| false)
            .unwrap()
            .said
    };

    let made = does(Method::DocsCreate, json!({ "text": "# New\n\nOpening.\n" }));
    let file = made["id"].as_str().unwrap();
    assert!(room.body(file).contains("Opening."));

    does(Method::DocsAppend, json!({ "id": file, "text": "More." }));
    assert!(room.body(file).contains("More."));
}

#[test]
fn the_print_of_the_one_that_changed_is_the_one_the_next_write_takes() {
    let room = room();
    let file = room.doc(TRIP);
    for who in [
        holding(&json!("everything"), &["docs.write"]),
        holding(&json!("everything"), &["docs.write", "docs.read"]),
    ] {
        let item = json!({ "id": file, "fields": { "by": who.granted.len() } });
        let all = room.sets(&who, json!({ "items": [item] })).unwrap();
        let print = many::print_of(&held(&room.session), &passing(&who), &all).unwrap();
        let reads = who.granted.len() > 2;
        assert_eq!(print == docs::print_of_text(&room.body(&file)), reads);

        let args = json!({ "id": file, "print": print, "text": TRIP });
        let hand = crate::plugins::asking::writing::Hand::default();
        let method = tisty_plugin::bridge::Method::DocsUpdate;
        crate::plugins::asking::writing::testing::call(
            &room.session,
            &who,
            method,
            &args,
            &hand,
            &|| false,
        )
        .unwrap();
        assert_eq!(room.body(&file), TRIP);
    }
    let both = [room.doc(TRIP), room.doc(TRIP)].map(|id| json!({ "id": id, "addTags": ["new"] }));
    let all = room.sets(&organizer(), json!({ "items": both })).unwrap();
    assert_eq!(
        many::print_of(&held(&room.session), &passing(&organizer()), &all),
        None
    );
}

fn folder_of(room: &Room, id: Ulid) -> Option<Ulid> {
    held(&room.session).state.docs[&id].folder
}

#[test]
fn each_goes_to_its_folder_with_its_fields_and_one_undo_takes_all_back() {
    let room = room();
    let (trips, done) = (room.folder_in("Trips", None), room.folder_in("Done", None));
    let (one, a) = room.doc_in(TRIP, None);
    let (two, b) = room.doc_in("# Two\n", Some(trips));
    let (three, c) = room.doc_in("# Three\n", Some(trips));
    let args = json!({ "items": [
        { "id": a, "fields": { "status": "ready" }, "folder": trips.to_string() },
        { "id": b, "folder": done.to_string() },
        { "id": c, "folder": null },
    ] });

    let (all, moved) = room.files(&organizer(), args.clone()).unwrap();

    assert!(room.body(&a).contains("status: ready"));
    let at = || [one, two, three].map(|id| folder_of(&room, id));
    assert_eq!(at(), [Some(trips), Some(done), None]);
    let told = super::done(&all, &|file| file != c);
    let told: Vec<(Did, &str)> = told
        .iter()
        .map(|one| (one.did, one.title.as_str()))
        .collect();
    let wanted = [
        (Did::DocChanged, "Trip"),
        (Did::DocMoved, "Trip"),
        (Did::DocMoved, "Two"),
    ];
    assert_eq!(told, wanted);

    many::undone(&room.session, &all, &moved).unwrap();
    assert_eq!(room.body(&a), TRIP);
    assert_eq!(at(), [None, Some(trips), Some(trips)]);

    let mut only_try = args;
    only_try["try"] = json!(true);
    assert!(room.files(&organizer(), only_try).unwrap().1.is_empty());
    assert_eq!(at(), [None, Some(trips), Some(trips)]);
}

#[test]
fn one_that_cannot_go_keeps_every_field_as_it_was() {
    let room = room();
    let (at, mine) = (room.folder_in("Trips", None), room.folder_in("Mine", None));
    let (a, b) = (
        room.doc_in(TRIP, Some(at)).1,
        room.doc_in("# B\n", Some(at)).1,
    );
    let item = |file: &str, folder: Value| json!({ "id": file, "fields": { "status": "ready" }, "folder": folder });
    for (folder, why) in [
        (json!(mine.to_string()), Refused::Missing),
        (json!(null), Refused::Missing),
        (json!(Ulid::generate().to_string()), Refused::Missing),
    ] {
        let items = json!({ "items": [item(&a, json!(at.to_string())), item(&b, folder)] });
        assert_eq!(room.files(&within(at), items).unwrap_err().why, why);
        assert_eq!(room.body(&a), TRIP);
    }
}

#[test]
fn undoing_both_takes_neither_back_when_one_was_moved_since() {
    let room = room();
    let (at, other) = (room.folder_in("Trips", None), room.folder_in("Mine", None));
    let (id, file) = room.doc_in(TRIP, None);
    let item = json!({ "id": file, "fields": { "status": "ready" }, "folder": at.to_string() });
    let (all, moved) = room
        .files(&organizer(), json!({ "items": [item] }))
        .unwrap();
    room.does(filed(id, Some(Some(other)), None));

    let why = many::undone(&room.session, &all, &moved).unwrap_err();

    assert_eq!(why.code, "undoChanged");
    assert!(room.body(&file).contains("status: ready"));
}

#[test]
fn two_languages_of_one_document_never_go_to_two_folders() {
    let room = room();
    let (at, other) = (room.folder_in("Trips", None), room.folder_in("Mine", None));
    let (first, a) = room.doc_in("---\nlang: en\n---\n# Trip\n", None);
    let (second, b) = room.doc_in("---\nlang: es\n---\n# Viaje\n", None);
    let d = Tongue { of: Some(first) };
    room.does(Op::DocTongue { id: second, d });
    let to = |one: Ulid, two: Ulid| {
        json!({ "items": [
        { "id": a, "folder": one.to_string() }, { "id": b, "folder": two.to_string() },
    ] })
    };
    let why = room.files(&organizer(), to(at, other)).unwrap_err().why;
    assert_eq!(why, Refused::Unfit);
    room.files(&organizer(), to(at, at)).unwrap();
    assert_eq!(
        [first, second].map(|id| folder_of(&room, id)),
        [Some(at); 2]
    );
}

#[test]
fn an_undo_that_cannot_be_saved_leaves_the_words_and_the_folder_as_the_call_did() {
    let room = room();
    let at = room.folder_in("Trips", None);
    let (id, file) = room.doc_in(TRIP, None);
    let item = json!({ "id": file, "fields": { "status": "ready" }, "folder": at.to_string() });
    let (all, moved) = room
        .files(&organizer(), json!({ "items": [item] }))
        .unwrap();
    let held_by_another = {
        let now = held(&room.session);
        let at = now.paths.store().join(&now.config.device_id.0);
        let lock = std::fs::File::create(at.join(".lock")).unwrap();
        lock.lock().unwrap();
        lock
    };

    assert!(many::undone(&room.session, &all, &moved).is_err());

    assert!(room.body(&file).contains("status: ready"));
    drop(held_by_another);
    many::undone(&room.session, &all, &moved).unwrap();
    assert_eq!(
        (room.body(&file).as_str(), folder_of(&room, id)),
        (TRIP, None)
    );
}
