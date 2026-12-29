use serde_json::json;
use tisty_core::model;

use super::*;

impl Room {
    fn made(&self, body: &str) -> Doc {
        let mut now = crate::held(&self.session);
        let file = made_with(&mut now, None, None, body).unwrap().id;
        drop(now);
        self.doc_of(&json!(file))
    }

    fn kept(&self, doc: &Doc) -> Kept {
        crate::held(&self.session).state.docs[&doc.id].clone()
    }

    fn hands(&self, doc: &Doc) -> Vec<model::Hand> {
        self.kept(doc).hands.into_iter().collect()
    }
}

#[test]
fn what_the_person_makes_and_saves_in_the_editor_holds_nobody_else() {
    let room = room();
    let doc = room.made(OLD);
    room.person_writes(&doc, "# Notes\n\nnew");
    room.person_writes(&doc, "# Notes\n\nnewer");

    assert_eq!(room.hands(&doc), []);
}

#[test]
fn a_plugin_stays_told_after_the_person_types_over_it() {
    let room = room();
    let doc = room.made(OLD);
    room.append(&scribe(), &doc, "theirs").unwrap();
    room.person_writes(&doc, "# Notes\n\nold\n\ntheirs, mended");

    assert_eq!(room.hands(&doc), [model::Hand::Plugin(WRITER.into())]);
}

#[test]
fn words_typed_over_a_text_changed_outside_tisty_are_not_all_the_persons() {
    let room = room();
    let doc = room.made(OLD);
    let at = tisty_core::docs::resolve(&room.paths().docs(), &doc.file).unwrap();
    std::fs::write(at, "# Notes\n\nfrom another program\n").unwrap();
    crate::answers::laying::saved(
        &room.session,
        doc.file.clone(),
        "# Notes\n\nfrom another program, and mine\n".to_owned(),
        Some(true),
        None,
        None,
    )
    .map(|_| ())
    .unwrap_or_else(|_| panic!("the person's words were not saved"));

    assert_eq!(room.hands(&doc), [model::Hand::Unknown]);
}

#[test]
fn a_sheet_is_told_the_same_for_a_plugin_that_came_with_tisty() {
    let room = room();
    let who = official("ideas", Reach::Everything);
    let doc = ideas_sheet(&room, &who);
    room.append(&who, &doc, "- one more").unwrap();
    room.person_writes(&doc, &format!("{}\nmine\n", room.body(&doc)));

    assert_eq!(room.hands(&doc), [model::Hand::Sheet("ideas".into())]);
}

#[test]
fn what_the_person_said_in_the_quick_capture_is_theirs_whichever_plugin_files_it() {
    let room = room();
    let who = official("ideas", Reach::Everything);
    let hand = Hand {
        captured: Some("A thought".to_owned()),
        ..Hand::default()
    };
    let args = json!({"kind": "ideas", "title": "Ideas", "text": "A thought"});
    let made = call(
        &room.session,
        &who,
        Method::DocsAddEntry,
        &args,
        &hand,
        &|| false,
    )
    .unwrap();

    assert_eq!(room.hands(&room.doc_of(&made.said["id"])), []);
}

#[test]
fn a_copy_of_what_an_agent_may_have_told_is_marked_too_and_any_other_is_not() {
    let room = room();
    let (told, mine) = (room.made(OLD), room.made(OLD));
    let mut now = crate::held(&room.session);
    now.words_from(
        tisty_core::event::Provenance::default().talking(true),
        |now| now.retell(&told.file, "# Notes\n\ntold", None),
    );
    let copies = [&told, &mine].map(|doc| now.copy_doc(&doc.id.to_string()).unwrap().id);
    drop(now);

    let marked = copies.map(|file| room.kept(&room.doc_of(&json!(file))).talked);
    assert_eq!(marked, [true, false]);
}

#[test]
fn whoever_said_first_where_words_come_from_stands_and_a_panic_leaves_nothing_said() {
    let room = room();
    let mut now = crate::held(&room.session);
    let sheet = tisty_core::event::Provenance::by(Way::Sheet("ideas".into()));
    let typed = tisty_core::event::Provenance::by(Way::Typed);
    let (inside, talked, after) = now.words_from(sheet.clone(), |now| {
        let said = |now: &mut Session| now.store.provenance().cloned();
        let inside = now.words_from(typed.clone(), said);
        let talked = now.words_from(typed.talking(true), said);
        (inside, talked, said(now))
    });
    assert_eq!(inside, Some(sheet.clone()));
    assert_eq!(talked, Some(sheet.clone().talking(true)));
    assert_eq!(after, Some(sheet.clone()));

    let broke = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        now.words_from(sheet, |_| panic!("the write broke"))
    }));
    assert!(broke.is_err());
    assert_eq!(now.store.provenance(), None);
}
