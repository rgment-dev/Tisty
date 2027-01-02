use super::*;
use tisty_plugin::calls::Lacks;

const MONTH: &str = "Words of mine.\n\n> [!IDEA] 2026-12-26 10:11 · pink\n> Buy stamps\n\n**2026-12-26 11:30** · Helper\n\nWhat it did.";

fn keeper() -> Installed {
    let mut who = official("diary", Reach::Diary);
    who.granted.push(reads_the_diary());
    who
}

fn beside() -> Installed {
    let mut who = diary_only();
    let shows = grant("ui.sheets-others", Reach::Type("diary".to_owned()));
    for one in [reads_the_diary(), shows] {
        who.declared.push(one.clone());
        who.granted.push(one);
    }
    who
}

fn day_in(room: &Room) -> Doc {
    let said = room.diary(&keeper(), "start").unwrap().said;
    let page = room.doc_of(&said["id"]);
    room.person_writes(&page, &room.body(&page).replace("start", MONTH));
    page
}

impl Room {
    fn at(&self, page: &Doc, entry: &str) -> Value {
        let print = docs::print_of_text(&self.body(page));
        json!({"id": page.file, "print": print, "entry": entry})
    }

    fn correct(
        &self,
        who: &Installed,
        page: &Doc,
        entry: &str,
        text: &str,
        hand: &Hand,
    ) -> Result<Written, Fault> {
        let mut args = self.at(page, entry);
        args["text"] = json!(text);
        let hand = &facing(hand, &args);
        call(
            &self.session,
            who,
            Method::DocsUpdateEntry,
            &args,
            hand,
            &|| false,
        )
    }

    fn take(
        &self,
        who: &Installed,
        page: &Doc,
        entry: &str,
        hand: &Hand,
    ) -> Result<Written, Fault> {
        let args = self.at(page, entry);
        let hand = &facing(hand, &args);
        call(
            &self.session,
            who,
            Method::DocsDeleteEntry,
            &args,
            hand,
            &|| false,
        )
    }

    fn keeps(&self, page: &Doc, body: &str) -> bool {
        let data = self.paths().data().to_path_buf();
        let print = docs::print_of_text(body);
        history::read(&data, &page.file, &print).as_deref() == Some(body)
    }
}

#[test]
fn a_day_corrected_by_hand_stays_the_persons_own_and_what_it_said_is_kept() {
    let room = room();
    room.sign_as("Ana");
    let page = day_in(&room);
    let (who, was, before) = (keeper(), room.body(&page), room.log().len());

    let told = room
        .correct(&who, &page, "0.0", "Other words.", &typed(&who, "diary"))
        .unwrap();

    assert_eq!(
        room.body(&page),
        was.replace("Words of mine.", "Other words.")
    );
    assert_eq!(
        told.said["print"],
        json!(docs::print_of_text(&room.body(&page)))
    );
    assert!(!told.told);
    assert!(room.log()[before..].iter().all(|one| one.via.is_none()));
    assert!(room.keeps(&page, &was));
}

#[test]
fn through_a_plugin_of_someone_else_it_is_theirs_too_and_nothing_is_lost() {
    let room = room();
    room.sign_as("Ana");
    let page = day_in(&room);
    let (who, was, before) = (beside(), room.body(&page), room.log().len());

    for said in ["One.", "Two.", "Three."] {
        let told = room
            .correct(&who, &page, "0.0", said, &typed(&who, "diary"))
            .unwrap();
        assert!(!told.told);
    }

    assert_eq!(room.body(&page), was.replace("Words of mine.", "Three."));
    let log = room.log();
    assert!(log[before..].iter().all(|one| one.via.is_none()), "{log:?}");
    assert!(room.keeps(&page, &was));
}

fn month_before(room: &Room) -> Doc {
    let mut now = crate::held(&room.session);
    let root = now.paths.docs();
    let day = crate::today()
        .checked_sub(jiff::Span::new().months(2))
        .unwrap();
    let alone = docs::hold(&root).unwrap();
    let page = crate::answers::diary::opening(&mut now, &alone, day)
        .unwrap()
        .page;
    drop((alone, now));
    let page = room.doc_of(&json!(page));
    let title = room.body(&page);
    room.person_writes(&page, &format!("{}\n\n{MONTH}", title.trim_end()));
    page
}

#[test]
fn a_press_in_a_sheet_is_no_word_of_the_person_in_a_document_it_does_not_show() {
    for who in [keeper(), beside()] {
        let room = room();
        room.sign_as("Ana");
        let (shown, other) = (day_in(&room), month_before(&room));
        let hand = Hand {
            doc: Some(shown.file.clone()),
            ..typed(&who, "diary")
        };
        let (was, before) = (room.body(&other), room.log().len());

        let told = room.correct(&who, &other, "0.0", "Its words.", &hand);

        assert!(told.unwrap().told, "{}", who.id);
        let via = Some(through_plugin(&who.id));
        assert!(room.log()[before..].iter().all(|one| one.via == via));
        assert!(room.keeps(&other, &was));

        assert!(room.take(&who, &other, "0", &hand).unwrap().told);
        let mine = room.correct(&who, &shown, "0.0", "My words.", &hand);
        assert!(!mine.unwrap().told, "{}", who.id);
    }
}

#[test]
fn with_no_document_in_view_a_press_counts_only_for_what_is_new() {
    let room = room();
    let page = day_in(&room);
    let who = keeper();
    let mut args = room.at(&page, "0.0");
    args["text"] = json!("Its words.");
    let hand = typed(&who, "diary");
    let run = |method, args: &Value| {
        let written = call(&room.session, &who, method, args, &hand, &|| false);
        written.unwrap().told
    };

    assert!(run(Method::DocsUpdateEntry, &args));
    let new = json!({"kind": "diary", "text": "Today."});
    assert!(!run(Method::DocsAddEntry, &new));
}

#[test]
fn what_is_written_today_from_the_sheet_of_another_month_is_the_persons() {
    for who in [keeper(), beside()] {
        let room = room();
        let older = month_before(&room);
        let hand = Hand {
            doc: Some(older.file.clone()),
            ..typed(&who, "diary")
        };
        let args = json!({"kind": "diary", "text": "Today."});

        let added = call(
            &room.session,
            &who,
            Method::DocsAddEntry,
            &args,
            &hand,
            &|| false,
        )
        .unwrap();

        assert_ne!(added.said["id"], json!(older.file));
        assert!(!added.told, "{}", who.id);
    }
}

#[test]
fn one_nobody_chose_for_the_diary_signs_what_it_corrects() {
    let room = room();
    let page = day_in(&room);
    let (who, before) = (beside(), room.log().len());
    let hand = Hand {
        chosen: false,
        ..typed(&who, "diary")
    };

    assert!(
        room.correct(&who, &page, "0.0", "Its words.", &hand)
            .unwrap()
            .told
    );

    let via = Some(through_plugin(WRITER));
    assert!(room.log()[before..].iter().all(|one| one.via == via));
}

#[test]
fn an_entry_taken_out_is_kept_in_the_history_whoever_shows_it() {
    for who in [keeper(), beside()] {
        let room = room();
        let page = day_in(&room);
        let was = room.body(&page);

        room.take(&who, &page, "0.1", &typed(&who, "diary"))
            .unwrap();

        let now = room.body(&page);
        assert!(
            !now.contains("Buy stamps") && now.contains("What it did."),
            "{now}"
        );
        assert!(room.keeps(&page, &was), "{}", who.id);
    }
}

#[test]
fn one_taken_out_right_after_another_leaves_both_in_the_history() {
    let room = room();
    let page = day_in(&room);
    let who = keeper();
    let mut said = Vec::new();

    for _ in 0..3 {
        said.push(room.body(&page));
        room.take(&who, &page, "0.0", &typed(&who, "diary"))
            .unwrap();
    }

    for body in &said {
        assert!(room.keeps(&page, body), "{body}");
    }
}

#[test]
fn nothing_changes_without_a_hand_in_the_sheet() {
    let room = room();
    let page = day_in(&room);
    let (who, was) = (keeper(), room.body(&page));
    let none = Hand::default();
    let gesture = Fault::from(Refused::Lacks(Lacks::GESTURE));

    let corrected = room.correct(&who, &page, "0.0", "x", &none).unwrap_err();
    let taken = room.take(&who, &page, "0.0", &none).unwrap_err();
    let args = room.at(&page, "0.0");
    let shown = leaving(&room.session, &who, &args, &none, &|| false).unwrap_err();

    for fault in [corrected, taken, shown] {
        assert_eq!((fault.why, &fault.data), (Refused::Denied, &gesture.data));
    }
    assert_eq!(room.body(&page), was);
}

#[test]
fn what_would_go_is_shown_and_stays_until_the_yes() {
    let room = room();
    let page = day_in(&room);
    let (who, was) = (keeper(), room.body(&page));

    let args = room.at(&page, "0.1");
    let shown = leaving(&room.session, &who, &args, &typed(&who, "diary"), &|| false).unwrap();

    let shown = serde_json::to_value(shown).unwrap();
    let lines: Vec<&str> = shown["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["text"].as_str().unwrap())
        .collect();
    assert_eq!(shown["does"], "strikes");
    assert_eq!(lines, ["> [!IDEA] 2026-12-26 10:11 · pink", "> Buy stamps"]);
    assert_eq!(room.body(&page), was);
}

#[test]
fn an_entry_is_refused_as_any_other_write_is() {
    let room = room();
    let page = day_in(&room);
    let who = keeper();
    let hand = typed(&who, "diary");
    let why = |entry: &str, text: &str| {
        room.correct(&who, &page, entry, text, &hand)
            .unwrap_err()
            .why
    };

    assert_eq!(why("9", "x"), Refused::Missing);
    assert_eq!(why("0.9", "x"), Refused::Missing);
    assert_eq!(why("one", "x"), Refused::Invalid);
    assert_eq!(why("0", " \n"), Refused::Invalid);

    let book = {
        let now = crate::held(&room.session);
        let up = now.state.docs[&page.id].page_of.unwrap();
        Doc {
            id: up,
            file: now.state.docs[&up].file.clone(),
        }
    };
    let whole = room.correct(&who, &book, "0", "x", &hand).unwrap_err();
    assert_eq!(whole.why, Refused::Unfit);

    let mut old = room.at(&page, "0");
    old["print"] = json!("0".repeat(64));
    old["text"] = json!("x");
    let moved = call(
        &room.session,
        &who,
        Method::DocsUpdateEntry,
        &old,
        &hand,
        &|| false,
    )
    .unwrap_err();
    assert_eq!(moved.why, Refused::Changed);

    room.lock(book.id);
    let mut unlocking = keeper();
    let locked = grant("docs.locked", Reach::Everything);
    unlocking.declared.push(locked.clone());
    unlocking.granted.push(locked);
    let shut = |who: &Installed| room.correct(who, &page, "0", "x", &hand).unwrap_err().why;
    assert_eq!(
        (shut(&who), shut(&unlocking)),
        (Refused::Missing, Refused::Locked)
    );
}

#[test]
fn a_section_of_any_document_is_corrected_and_signed_by_the_plugin() {
    let room = room();
    let doc = room.doc("# Trip\n\nBefore.\n\n## Bus\n\nAt nine.\n");
    let who = scribe();

    let told = room
        .correct(&who, &doc, "1", "At ten.", &typed(&who, "trip"))
        .unwrap();

    assert_eq!(room.body(&doc), "# Trip\n\nBefore.\n\n## Bus\n\nAt ten.\n");
    assert!(told.told);
    assert_eq!(noted_via(&room), Some(through_plugin(WRITER)));
}

#[test]
fn the_very_words_of_a_capture_are_the_persons_whoever_writes_them() {
    for (text, theirs) in [("  A thought\n", true), ("A thought, better", false)] {
        let room = room();
        let before = room.log().len();
        let hand = Hand {
            captured: Some("A thought".to_owned()),
            ..Hand::default()
        };
        let args = json!({"kind": "ideas", "title": "Ideas", "text": text});

        let told = call(
            &room.session,
            &scribe(),
            Method::DocsAddEntry,
            &args,
            &hand,
            &|| false,
        )
        .unwrap();

        assert_eq!(told.told, !theirs);
        let none = room.log()[before..].iter().all(|one| one.via.is_none());
        assert_eq!(none, theirs, "{text}");
    }
}

#[test]
fn an_official_with_no_hand_behind_it_signs_as_itself() {
    let room = room();
    let who = official("ideas", Reach::Everything);
    let doc = ideas_sheet(&room, &who);
    let args = json!({"id": doc.file, "print": room.print(&who, &doc), "text": room.body(&doc).replace("An idea", "Another")});

    let told = call(
        &room.session,
        &who,
        Method::DocsUpdate,
        &args,
        &Hand::default(),
        &|| false,
    )
    .unwrap();

    assert!(told.told);
    assert_eq!(noted_via(&room), Some("plugin:ideas".to_owned()));
}

fn words_too(mut args: Value) -> Value {
    args["keepNotes"] = json!(true);
    args
}

fn take_words(room: &Room, who: &Installed, page: &Doc, entry: &str) -> Result<Written, Fault> {
    let args = words_too(room.at(page, entry));
    let hand = facing(&typed(who, "diary"), &args);
    call(
        &room.session,
        who,
        Method::DocsDeleteEntry,
        &args,
        &hand,
        &|| false,
    )
}

#[test]
fn the_words_of_an_entry_go_and_its_heading_and_notes_stay() {
    let room = room();
    let page = day_in(&room);
    let (who, was) = (keeper(), room.body(&page));
    let args = words_too(room.at(&page, "0"));

    let shown = leaving(&room.session, &who, &args, &typed(&who, "diary"), &|| false).unwrap();
    assert_eq!(room.body(&page), was);
    take_words(&room, &who, &page, "0").unwrap();

    let shown = serde_json::to_value(shown).unwrap();
    let lines: Vec<&str> = shown["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|one| one["text"].as_str())
        .filter(|one| !one.is_empty())
        .collect();
    assert_eq!(
        lines,
        [
            "Words of mine.",
            "**2026-12-26 11:30** · Helper",
            "What it did."
        ]
    );
    let now = room.body(&page);
    assert!(now.contains("> Buy stamps"), "{now}");
    for gone in lines {
        assert!(!now.contains(gone), "{now}");
    }
    let heading = was.lines().find(|one| one.starts_with("## ")).unwrap();
    assert!(now.contains(heading), "{now}");
    assert!(room.keeps(&page, &was));
}

#[test]
fn keeping_the_notes_is_invalid_for_a_piece_and_for_an_entry_with_no_notes() {
    let noted = room();
    let page = day_in(&noted);
    let who = keeper();
    let bare = room();
    let plain = bare.diary(&who, "Only words.").unwrap().said;
    let plain = bare.doc_of(&plain["id"]);
    for (room, on, entry) in [(&noted, &page, "0.1"), (&bare, &plain, "0")] {
        let was = room.body(on);
        let args = words_too(room.at(on, entry));
        let shown = leaving(&room.session, &who, &args, &typed(&who, "diary"), &|| false);

        let taken = take_words(room, &who, on, entry);

        assert_eq!(shown.unwrap_err(), Fault::invalid("keepNotes"), "{entry}");
        assert_eq!(taken.unwrap_err(), Fault::invalid("keepNotes"), "{entry}");
        assert_eq!(room.body(on), was);
    }
}

// Whatever this build serves, one made for 1.0 is told these very bytes.
#[test]
fn what_one_made_for_the_first_api_is_told_never_changes() {
    let room = room();
    let who = scribe();
    let doc = room.doc("---\nview: notes\n---\n\n# Ideas\n\n> [!IDEA] Groceries\n> milk\n\n> [!IDEA] 2026-12-20 09:30 · teal\n> Bread\n");
    let asks = |method: Method, args: Value| {
        crate::plugins::door::bridge::call_until(&room.session, &who, method, &args, &|| false)
            .unwrap()
            .to_string()
    };
    let print = docs::print_of_text(&room.body(&doc));
    let id = &doc.file;

    let listed = asks(Method::DocsListEntries, json!({"id": id}));
    let drawn = asks(
        Method::DocsDraw,
        json!({"id": id, "print": print, "entries": ["1"]}),
    );
    let written = room
        .correct(&who, &doc, "0", "bread", &typed(&who, "ideas"))
        .unwrap();

    let sorted = |said: &str| serde_json::from_str::<Value>(said).unwrap().to_string();
    assert_eq!(
        listed,
        sorted(&format!(
            r#"{{"items":[{{"entry":"0","heading":"Groceries","level":null,"day":null,"pieces":[{{"entry":"0.0","kind":"note","text":{{"text":"Groceries\nmilk","cut":false}},"via":null,"at":null}}]}},{{"entry":"1","heading":"2026-12-20 09:30 · teal","level":null,"day":null,"pieces":[{{"entry":"1.0","kind":"note","text":{{"text":"Bread","cut":false}},"via":null,"at":"2026-12-20 09:30"}}]}}],"next":null,"print":"{print}"}}"#
        ))
    );
    assert_eq!(
        drawn,
        sorted(
            r#"{"items":[{"entry":"1","html":"<section data-entry=\"1.0\"><p data-at=\"60-100\">Bread</p></section>"}],"next":null}"#
        )
    );
    let print = docs::print_of_text(&room.body(&doc));
    assert_eq!(
        written.said.to_string(),
        sorted(&format!(r#"{{"id":"{id}","print":"{print}"}}"#))
    );
    assert!(room.body(&doc).contains("> [!IDEA]\n> bread\n"));
}
