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
fn the_text_a_new_document_starts_from_is_not_taken_as_the_persons() {
    let room = room();
    let doc = room.made("");
    let body = "# Ana\n\nDear friend\n".to_owned();
    let file = doc.file.clone();
    let saved = crate::answers::laying::saved(&room.session, file, body, Some(true), None, None);

    assert!(saved.is_ok());

    assert!(room.hands(&doc).contains(&model::Hand::Unknown));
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
    now.words_from(tisty_core::event::Whence::default().talking(true), |now| {
        now.retell(&told.file, "# Notes\n\ntold", None)
    });
    let copies = [&told, &mine].map(|doc| now.copy_doc(&doc.id.to_string()).unwrap().id);
    drop(now);

    let marked = copies.map(|file| room.kept(&room.doc_of(&json!(file))).talked);
    assert_eq!(marked, [true, false]);
}

#[test]
fn whoever_said_first_where_words_come_from_stands_and_a_panic_leaves_nothing_said() {
    let room = room();
    let mut now = crate::held(&room.session);
    let sheet = tisty_core::event::Whence::by(Way::Sheet("ideas".into()));
    let typed = tisty_core::event::Whence::by(Way::Typed);
    let (inside, talked, after) = now.words_from(sheet.clone(), |now| {
        let said = |now: &mut Session| now.store.whence().cloned();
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
    assert_eq!(now.store.whence(), None);
}

#[test]
fn what_the_person_writes_in_the_diary_is_theirs_and_what_a_plugin_adds_is_told() {
    let room = room();
    let day = crate::today();
    for words in ["Morning.", "Evening."] {
        let mut now = crate::held(&room.session);
        let root = now.paths.docs();
        let alone = docs::hold(&root).unwrap();
        crate::answers::diary::writing(&mut now, alone, words, day).unwrap();
    }
    let mut now = crate::held(&room.session);
    let root = now.paths.docs();
    let today = crate::answers::diary::opening(&mut now, &root, day).unwrap();
    drop(now);
    let [book, page] = [today.book, today.page].map(|file| room.doc_of(&json!(file)));
    assert_eq!((room.hands(&book), room.hands(&page)), (vec![], vec![]));

    room.diary(&diary_only(), "Theirs.").unwrap();
    assert_eq!(room.hands(&page), [model::Hand::Plugin(WRITER.into())]);
}

#[test]
fn approving_a_sheets_words_as_they_stand_makes_them_the_persons() {
    let room = room();
    let who = official("ideas", Reach::Everything);
    let doc = room.made("# Ideas\n");
    let mut now = crate::held(&room.session);
    let sheet = tisty_core::event::Whence::by(Way::Sheet(who.id));
    let body = "# Ideas\n\nin the sheet\n";
    now.words_from(sheet, |now| now.retell_written(&doc.file, body, None));
    drop(now);
    assert_eq!(room.hands(&doc), [model::Hand::Sheet("ideas".into())]);

    let mut now = crate::held(&room.session);
    assert!(now.retell_written(&doc.file, body, None));
    assert!(!now.retell_written(&doc.file, body, None), "said once");
    drop(now);
    assert_eq!(room.hands(&doc), []);
}

#[test]
fn a_captured_line_over_a_text_changed_outside_tisty_does_not_hide_it() {
    let room = room();
    let who = official("ideas", Reach::Everything);
    let doc = ideas_sheet(&room, &who);
    let at = tisty_core::docs::resolve(&room.paths().docs(), &doc.file).unwrap();
    let foreign = format!("{}\nfrom another program\n", room.body(&doc));
    std::fs::write(at, foreign).unwrap();
    let hand = Hand {
        captured: Some("A thought".to_owned()),
        ..Hand::default()
    };
    let args = json!({"kind": "ideas", "title": "Ideas", "text": "A thought"});
    call(
        &room.session,
        &who,
        Method::DocsAddEntry,
        &args,
        &hand,
        &|| false,
    )
    .unwrap();

    assert!(room.hands(&doc).contains(&model::Hand::Unknown));
}

#[test]
fn an_empty_sheet_and_the_words_of_the_page_list_are_nobody_elses() {
    let room = room();
    let mut now = crate::held(&room.session);
    let sheet = crate::answers::brainstorming::beginning(&mut now, "Ideas").unwrap();
    drop(now);
    assert_eq!(room.hands(&room.doc_of(&json!(sheet))), []);

    let book = room.made("# Book\n");
    let mut now = crate::held(&room.session);
    let page = made_with(&mut now, None, Some(book.id), "# First\n")
        .unwrap()
        .id;
    drop(now);
    room.person_writes(
        &book,
        &format!("# Book\n\n{}\n", tisty_core::refs::card(&page, "First")),
    );
    room.person_writes(&room.doc_of(&json!(page)), "# Second\n");
    assert!(room.body(&book).contains("Second"), "{}", room.body(&book));
    assert_eq!(room.hands(&book), []);
}

#[test]
fn a_write_that_talks_and_the_person_approves_is_both_theirs_and_marked() {
    let room = room();
    let doc = room.made(OLD);
    let mut now = crate::held(&room.session);
    let talking = tisty_core::event::Whence::default().talking(true);
    now.words_from(talking, |now| {
        now.retell_written(&doc.file, "# Notes\n\ntold", None)
    });
    drop(now);

    let kept = room.kept(&doc);
    assert_eq!((kept.hands.len(), kept.talked), (0, true));
}

#[test]
fn only_the_sheet_of_what_comes_with_tisty_writes_as_the_person() {
    use tisty_core::model::Hand as Wrote;
    let approved = Approved::default();
    for who in [
        official("diary", Reach::Everything),
        plugin("kanban-board", Provenance::Reviewed, Reach::Everything, &[]),
    ] {
        assert!(approved.open(who));
    }
    let sheet = |id: &str| persons(&approved, &Wrote::Sheet(id.to_owned()));

    assert!(sheet("diary"));
    assert!(!sheet("kanban-board") && !sheet("ideas"));
    for other in [
        Wrote::Plugin("diary".to_owned()),
        Wrote::Mirror("diary".to_owned()),
        Wrote::Assistant,
        Wrote::Earlier,
        Wrote::Unknown,
    ] {
        assert!(!persons(&approved, &other), "{other:?}");
    }
}
