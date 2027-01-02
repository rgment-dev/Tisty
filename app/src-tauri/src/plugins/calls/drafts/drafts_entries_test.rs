use tisty_plugin::bridge::Method;

use super::*;

const SHEET: &str = "---\nview: notes\n---\n\n# Ideas\n\nLoose.\n\n> [!IDEA] 2026-12-20 09:30 · teal\n> Bread\n\n> [!IDEA] Groceries\n> milk\n\n> [!IDEA] 2026-12-22 08:00 · lime\n>no space  \n";
const PAGES: &str =
    "# Book\n\n## One\n\nfirst\n\n\n\nsecond\n\n## Two\n\nsame\n\n## Three\n\nsame\n";
const FIRST: &str = "first\n\n\n\nsecond";
const PAGE: Page<'static> = Page {
    name: "page",
    hand: None,
    shown: None,
    block: None,
};

fn writes() -> Installed {
    let mut who = plugin("scribe", Provenance::Loose, &[DOCS, "docs.read"]);
    let read = who.granted.iter().find(|one| one.id == "docs.read");
    let days = read.cloned().map(|one| Grant {
        id: "docs.private".to_owned(),
        reach: Reach::Type("diary".to_owned()),
        ..one
    });
    who.granted.extend(days);
    who.declared.clone_from(&who.granted);
    who.api = "1.1.0".to_owned();
    who
}

struct One {
    id: String,
    print: String,
}

impl Room {
    fn entries(&self, who: &Installed, doc: &str) -> Vec<Value> {
        let args = said!({ "id": doc });
        let method = Method::DocsListEntries;
        let all =
            crate::plugins::door::bridge::call_until(&self.session, who, method, &args, &|| false);
        all.unwrap()["items"].as_array().unwrap().clone()
    }

    fn one(&self, who: &Installed, doc: &str, nth: usize) -> One {
        let all = self.entries(who, doc);
        let said = |field: &str| all[nth][field].as_str().unwrap().to_owned();
        One {
            id: said("entry"),
            print: said("print"),
        }
    }

    fn holds(&self, who: &Installed, page: Page<'_>, doc: &str, one: &One, text: &str) -> String {
        let args = said!({ "to": in_doc(doc, &one.id), "text": text, "print": one.print });
        let held = self.call(who, page, "drafts.hold", args).unwrap();
        held["draft"].as_str().unwrap().to_owned()
    }

    fn saves(&self, who: &Installed, page: Page<'_>, draft: &str) -> Answer {
        self.call(who, page, "drafts.save", said!({ "draft": draft }))
    }
}

fn in_doc(doc: &str, entry: &str) -> Value {
    said!({ "of": { "doc": doc, "entry": entry } })
}

#[test]
fn an_entry_takes_its_words_wherever_it_went_and_nothing_else_changes() {
    let room = room();
    let who = writes();
    let doc = room.doc(SHEET);
    let bread = room.one(&who, &doc, 1);
    let draft = room.holds(&who, PAGE, &doc, &bread, "Rye");
    let moved = SHEET.replace("Loose.", "Looser.\n\n> [!IDEA] pink\n> First");
    room.else_writes(&doc, &moved);

    let saved = room.saves(&who, PAGE, &draft).unwrap();

    assert_eq!(saved["answer"], "done");
    assert_eq!(room.body(&doc), moved.replace("> Bread", "> Rye"));
    let now = room.one(&who, &doc, 2);
    assert_eq!(saved["things"], said!([{ "doc": doc, "entry": bread.id }]));
    assert_eq!(
        (now.id, now.print.as_str()),
        (bread.id, saved["print"].as_str().unwrap())
    );
    assert!(room.texts(&who).is_empty());
}

#[test]
fn words_of_an_entry_that_is_gone_are_offered_and_go_in_no_other() {
    let mut room = room();
    let who = writes();
    let doc = room.doc(PAGES);
    let two = room.one(&who, &doc, 1);
    let draft = room.holds(&who, PAGE, &doc, &two, "mine");
    let left = PAGES.replace("## Two\n\nsame\n\n", "");
    room.else_writes(&doc, &left);

    assert_eq!(room.saves(&who, PAGE, &draft), Err(Refused::Missing));
    room.closes(&who, "page");
    room.again();
    room.begins(&who);

    assert_eq!(room.body(&doc), left);
    let items = room.items(&who, Page::one("next"));
    assert_eq!(items[0]["text"], "mine");
    assert_eq!(items[0]["state"], "lost");
}

#[test]
fn a_whole_draft_waits_in_a_document_and_in_an_entry_once_another_wrote_there() {
    let room = room();
    let who = writes();
    for of_entry in [false, true] {
        let doc = room.doc(PAGES);
        let one = room.one(&who, &doc, 0);
        let (to, text, print) = match of_entry {
            true => (
                in_doc(&doc, &one.id),
                "first, mine\n\n\n\nsecond".to_owned(),
                one.print,
            ),
            false => (
                said!({ "of": { "doc": doc } }),
                PAGES.replace("first", "first, mine"),
                room.print(&doc),
            ),
        };
        let args = said!({ "to": to, "text": text, "print": print, "whole": true });
        let held = room.call(&who, PAGE, "drafts.hold", args).unwrap();
        assert_eq!(held["whole"], true);
        let theirs = PAGES.replace("second", "second, theirs");
        room.else_writes(&doc, &theirs);

        let draft = held["draft"].as_str().unwrap();
        let saved = room.saves(&who, PAGE, draft).unwrap();
        assert_eq!(saved["answer"], "waiting");
        room.closes(&who, "page");
        assert_eq!(room.body(&doc), theirs);

        room.else_writes(&doc, PAGES);
        let saved = room.saves(&who, PAGE, draft).unwrap();
        assert_eq!(saved["answer"], "done");
        assert_eq!(room.body(&doc), PAGES.replace("first", "first, mine"));
    }
}

#[test]
fn what_another_wrote_in_the_same_entry_is_put_together_or_waits_whole() {
    let room = room();
    let who = writes();
    let doc = room.doc(PAGES);
    let one = room.one(&who, &doc, 0);
    let draft = room.holds(&who, PAGE, &doc, &one, "first, mine\n\n\n\nsecond");
    room.else_writes(&doc, &PAGES.replace("second", "second, theirs"));
    let saved = room.saves(&who, PAGE, &draft).unwrap();
    assert_eq!(saved["answer"], "done");
    let both = PAGES
        .replace("first", "first, mine")
        .replace("second", "second, theirs");
    assert_eq!(room.body(&doc), both);

    let args = said!({
        "to": in_doc(&doc, &one.id), "text": "first, mine and more\n\n\n\nsecond",
        "print": saved["print"],
    });
    let next = room.call(&who, PAGE, "drafts.hold", args).unwrap();
    room.saves(&who, PAGE, next["draft"].as_str().unwrap())
        .unwrap();
    let both = both.replace("mine", "mine and more");
    assert_eq!(room.body(&doc), both, "theirs stays");

    let one = room.one(&who, &doc, 0);
    let text = "first, only mine\n\n\n\nsecond, theirs";
    let draft = room.holds(&who, Page::one("other"), &doc, &one, text);
    let theirs = both.replace("mine and more", "only theirs");
    room.else_writes(&doc, &theirs);
    let saved = room.saves(&who, Page::one("other"), &draft).unwrap();
    assert_eq!(saved["answer"], "waiting");
    assert_eq!(room.body(&doc), theirs);
    assert_eq!(room.texts(&who), [text]);
}

#[test]
fn two_windows_on_one_entry_share_its_draft_and_two_entries_do_not() {
    let room = room();
    let who = writes();
    let doc = room.doc(PAGES);
    let (two, three) = (room.one(&who, &doc, 1), room.one(&who, &doc, 2));
    let first = room.holds(&who, PAGE, &doc, &two, "same, a");
    let other = Page::one("other");
    let seen = room
        .call(&who, other, "drafts.get", in_doc(&doc, &two.id))
        .unwrap();
    assert_eq!(seen["items"][0]["draft"], first.as_str());
    assert_eq!(room.holds(&who, other, &doc, &two, "same, a"), first);
    let apart = room.holds(&who, PAGE, &doc, &three, "same, c");
    assert_ne!(apart, first);

    room.saves(&who, PAGE, &apart).unwrap();
    room.saves(&who, other, &first).unwrap();
    let wanted = PAGES
        .replacen("same", "same, a", 1)
        .replace("## Three\n\nsame", "## Three\n\nsame, c");
    assert_eq!(room.body(&doc), wanted);
}

#[test]
fn a_cut_after_an_entry_was_written_neither_writes_it_again_nor_keeps_it() {
    for taken_out in [false, true] {
        let mut room = room();
        let who = writes();
        let doc = room.doc(PAGES);
        let two = room.one(&who, &doc, 1);
        let draft = room.holds(&who, PAGE, &doc, &two, "mine");
        let file = paths_of(&room.session)
            .plugin_drafts()
            .join(key_of(&whose(&who)))
            .join(format!("{draft}.draft"));
        let whole = PAGES.replacen("same", "mine", 1);
        room.at(&who, PAGE, |desk| {
            let (one, _) = desk.found(&draft).unwrap();
            let print = docs::print_of_text(&whole);
            desk.sending(&one, &doc, print, 0).unwrap();
        });
        let cut = std::fs::read(&file).unwrap();
        room.saves(&who, PAGE, &draft).unwrap();
        assert_eq!(room.body(&doc), whole);
        std::fs::write(&file, cut).unwrap();
        if taken_out {
            room.else_writes(&doc, PAGES);
        }
        let stands = room.body(&doc);
        room.again();
        room.begins(&who);
        assert_eq!(room.body(&doc), stands);
        assert!(room.texts(&who).is_empty());
    }
}

#[test]
fn a_cut_before_an_entry_was_written_saves_it_at_the_next_start() {
    let mut room = room();
    let who = writes();
    let doc = room.doc(PAGES);
    let two = room.one(&who, &doc, 1);
    room.holds(&who, PAGE, &doc, &two, "mine");
    room.again();
    room.begins(&who);
    assert_eq!(room.body(&doc), PAGES.replacen("same", "mine", 1));
}

#[test]
fn held_in_a_sheet_an_entry_is_the_persons_only_in_the_document_it_shows() {
    for (shown, told) in [(0, false), (1, true)] {
        let room = room();
        let who = writes();
        let docs = [room.doc(SHEET), room.doc(SHEET)];
        let one = room.one(&who, &docs[0], 1);
        let page = Page {
            hand: Some("ideas"),
            shown: Some(&docs[shown]),
            ..PAGE
        };
        room.holds(&who, page, &docs[0], &one, "Rye bread");
        let did = room.closes(&who, "page");
        let [Did::Written(written)] = did.as_slice() else {
            panic!("it was not saved");
        };
        assert_eq!(written.told, told);
        assert_eq!(room.body(&docs[0]), SHEET.replace("Bread", "Rye bread"));
    }
}

#[test]
fn an_entry_of_a_day_goes_on_with_a_heading_of_its_own() {
    let room = room();
    let who = writes();
    let typed = Page {
        hand: Some("diary"),
        ..PAGE
    };
    let to = said!({ "kind": "diary" });
    let new = said!({ "to": to, "text": "morning" });
    let new = room.call(&who, PAGE, "drafts.hold", new).unwrap();
    let saved = room.saves(&who, PAGE, new["draft"].as_str().unwrap());
    let doc = saved.unwrap()["things"][0]["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let all = room.entries(&who, &doc);
    let piece = all
        .iter()
        .flat_map(|one| one["pieces"].as_array().unwrap())
        .find(|one| one["text"]["text"].as_str().unwrap().contains("morning"))
        .unwrap();
    let one = One {
        id: piece["entry"].as_str().unwrap().to_owned(),
        print: piece["print"].as_str().unwrap().to_owned(),
    };
    let unasked = room.holds(&who, Page::one("alone"), &doc, &one, "rewritten");
    let saved = room.saves(&who, Page::one("alone"), &unasked);
    assert_eq!(saved, Err(Refused::Denied));
    let named = said!({ "draft": unasked });
    room.call(&who, Page::one("alone"), "drafts.drop", named)
        .unwrap();
    assert!(!room.body(&doc).contains("rewritten"));

    let text = format!(
        "{}\n\n# A title\n\nnoon",
        piece["text"]["text"].as_str().unwrap()
    );
    let draft = room.holds(&who, typed, &doc, &one, &text);
    assert_eq!(room.saves(&who, typed, &draft).unwrap()["answer"], "done");

    let more = text.replace("A title", "A longer title");
    let now = room.body(&doc);
    assert!(now.contains("### A title"), "{now}");
    let args = said!({ "to": in_doc(&doc, &one.id), "text": more, "draft": draft });
    let next = room.call(&who, typed, "drafts.hold", args).unwrap();
    assert_eq!(next["state"], "same");
    let saved = room.saves(&who, typed, next["draft"].as_str().unwrap());
    assert_eq!(saved.unwrap()["answer"], "done");
    assert_eq!(room.body(&doc), now.replace("A title", "A longer title"));
}

#[test]
fn an_entry_is_held_only_by_its_id_and_where_the_plugin_may_write() {
    let room = room();
    let who = writes();
    let doc = room.doc(PAGES);
    let two = room.one(&who, &doc, 1);
    let hold = |who: &Installed, doc: &str, entry: &str| {
        let args = said!({ "to": in_doc(doc, entry), "text": "x", "was": "same" });
        room.call(who, PAGE, "drafts.hold", args)
    };
    assert_eq!(hold(&who, &doc, "2"), Err(Refused::Invalid));
    assert_eq!(hold(&who, &doc, "e000000000"), Err(Refused::Missing));
    let other = room.doc("# Other\n\n## A\n\na\n");
    assert_eq!(hold(&who, &other, &two.id), Err(Refused::Missing));
    let reads = plugin("reader", Provenance::Loose, &["docs.read"]);
    assert!(hold(&reads, &doc, &two.id).is_err());

    let draft = room.holds(&who, PAGE, &doc, &two, "mine");
    let less = plugin("scribe", Provenance::Loose, &["docs.read"]);
    assert!(room.saves(&less, PAGE, &draft).is_err());
    assert_eq!(room.body(&doc), PAGES);
    assert_eq!(room.texts(&who), ["mine"]);
}

#[test]
fn words_an_entry_cannot_take_stay_held() {
    let room = room();
    let who = writes();
    let doc = room.doc(PAGES);
    let two = room.one(&who, &doc, 1);
    let draft = room.holds(&who, PAGE, &doc, &two, "```\nnever closed");
    assert_eq!(room.saves(&who, PAGE, &draft), Err(Refused::Unfit));
    assert_eq!(room.body(&doc), PAGES);
    assert_eq!(room.texts(&who), ["```\nnever closed"]);
}

#[test]
fn an_entry_that_changed_before_the_first_word_was_held_takes_it_all_the_same() {
    for whole in [false, true] {
        let room = room();
        let who = writes();
        let doc = room.doc(PAGES);
        let one = room.one(&who, &doc, 0);
        let print = match whole {
            true => room.print(&doc),
            false => one.print.clone(),
        };
        room.else_writes(&doc, &PAGES.replacen("second", "second, theirs", 1));
        let mine = FIRST.replace("first", "first, mine");
        let args = said!({ "to": in_doc(&doc, &one.id), "text": mine.as_str(), "print": print });
        let held = room.call(&who, PAGE, "drafts.hold", args).unwrap();
        let saved = room.saves(&who, PAGE, held["draft"].as_str().unwrap());
        assert_eq!(saved.unwrap()["answer"], "done");
        let both = PAGES.replace(FIRST, &mine.replace("second", "second, theirs"));
        assert_eq!(room.body(&doc), both);
    }
}

#[test]
fn an_entry_that_goes_by_another_of_its_ids_is_still_the_same_place() {
    let room = room();
    let who = writes();
    let doc = room.doc(PAGES);
    room.one(&who, &doc, 0);
    room.else_writes(&doc, &PAGES.replace("## One", "## Uno"));
    let one = room.one(&who, &doc, 0);
    let to = in_doc(&doc, &one.id);
    let mine = FIRST.replace("first", "first, mine");
    let args = said!({ "to": to, "text": mine.as_str(), "print": one.print });
    let first = room.call(&who, PAGE, "drafts.hold", args).unwrap();
    room.else_writes(
        &doc,
        &room.body(&doc).replacen("second", "second, theirs", 1),
    );
    let saved = room
        .saves(&who, PAGE, first["draft"].as_str().unwrap())
        .unwrap();
    assert_eq!(saved["answer"], "done");

    let other = "e000000000";
    room.one(&who, &doc, 0);
    {
        let mut now = held(&room.session);
        let kept = now.state.papers().find(|kept| kept.file == doc).unwrap();
        let (id, mut led) = (kept.id, kept.entries_led.clone());
        let key = led.names[&one.id].clone();
        led.names.insert(other.to_owned(), key);
        let d = tisty_core::event::Entered {
            print: led.print,
            names: Some(led.names),
            still: None,
        };
        now.commit(tisty_core::event::Op::DocEntry { id, d })
            .unwrap();
    }
    assert_eq!(room.one(&who, &doc, 0).id, other);

    let more = mine.replace("mine", "mine and more");
    let args = said!({ "to": in_doc(&doc, other), "text": more.as_str(), "print": saved["print"] });
    let next = room.call(&who, PAGE, "drafts.hold", args).unwrap();
    let saved = room
        .saves(&who, PAGE, next["draft"].as_str().unwrap())
        .unwrap();
    assert_eq!(saved["answer"], "done");
    let body = room.body(&doc);
    assert!(
        body.contains(&more.replace("second", "second, theirs")),
        "{body}"
    );
}

fn into(doc: &str) -> Value {
    said!({ "doc": doc })
}

fn trash(room: &Room, doc: &str) {
    let mut now = held(&room.session);
    let id = now.state.papers().find(|one| one.file == doc).unwrap().id;
    now.commit(Op::DocTrash { id, with: None }).unwrap();
}

#[test]
fn a_new_entry_goes_into_the_document_it_names_though_another_is_of_its_type() {
    let mut room = room();
    let who = writes();
    let (other, doc) = (room.doc(SHEET), room.doc(SHEET));
    let args = said!({ "to": into(&doc), "text": "Rye", "whenClosed": "keep" });
    let one = room.call(&who, PAGE, "drafts.hold", args).unwrap();
    assert_eq!(one["to"], into(&doc));
    assert_eq!(one["state"], "same");
    room.again();

    let draft = room.items(&who, PAGE)[0]["draft"].clone();
    let saved = room.saves(&who, PAGE, draft.as_str().unwrap()).unwrap();

    assert_eq!(saved["answer"], "done");
    assert_eq!(saved["things"], said!([{ "doc": doc }]));
    assert_eq!(room.body(&doc).matches("Rye").count(), 1);
    assert_eq!(room.body(&other), SHEET);
    assert!(room.texts(&who).is_empty());
}

#[test]
fn a_new_entry_is_held_only_for_a_document_the_plugin_may_add_to() {
    let room = room();
    let (doc, sections) = (room.doc(SHEET), room.doc(PAGES));
    let holds = |who: &Installed, to: Value| {
        let args = said!({ "to": to, "text": "Rye" });
        room.call(who, PAGE, "drafts.hold", args)
    };
    let mut adds = writes();
    adds.granted.retain(|one| one.id == DOCS);
    adds.granted[0].id = "docs.add".to_owned();
    adds.declared.clone_from(&adds.granted);
    assert!(holds(&adds, into(&doc)).is_ok());
    assert_eq!(holds(&adds, into(&sections)), Err(Refused::Unfit));
    assert_eq!(holds(&adds, into("nowhere.md")), Err(Refused::Missing));
    let both = said!({ "doc": doc, "kind": "ideas", "title": "Ideas" });
    assert_eq!(holds(&adds, both), Err(Refused::Invalid));

    let mut far = writes();
    for one in &mut far.granted {
        one.reach = Reach::Folder(Ulid::generate().to_string());
    }
    assert_eq!(holds(&far, into(&doc)), Err(Refused::Missing));
    let draft = room.items(&adds, PAGE)[0]["draft"].clone();
    let saved = room.saves(&far, PAGE, draft.as_str().unwrap());
    assert_eq!(saved, Err(Refused::Missing));
    assert_eq!(room.body(&doc), SHEET);
    assert_eq!(room.texts(&adds), ["Rye"]);
}

#[test]
fn a_new_entry_waits_once_its_document_is_gone_and_goes_in_no_other() {
    let room = room();
    let who = writes();
    let (doc, other) = (room.doc(SHEET), room.doc(SHEET));
    let args = said!({ "to": into(&doc), "text": "Rye" });
    let draft = held_name(&room, &who, args);
    trash(&room, &doc);

    assert_eq!(room.saves(&who, PAGE, &draft), Err(Refused::Missing));
    let more = said!({ "to": into(&doc), "text": "Rye bread", "draft": draft });
    assert_eq!(held_name(&room, &who, more), draft);
    room.closes(&who, PAGE.name);
    purged(&paths_of(&room.session), &doc);

    let left = room.items(&who, PAGE);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["text"], "Rye bread");
    assert_eq!(left[0]["state"], "lost");
    assert_eq!(room.body(&other), SHEET);
}

#[test]
fn a_new_entry_cut_right_after_it_went_into_its_document_is_not_written_twice() {
    let mut room = room();
    let who = writes();
    let doc = room.doc(SHEET);
    let args = said!({ "to": into(&doc), "text": "Rye" });
    let draft = held_name(&room, &who, args);
    room.at(&who, Page::gone(), |desk| {
        let (draft, _) = desk.found(&draft).unwrap();
        let class = desk.kept.class_of(&doc).unwrap();
        let about = |doc: &str, was: &str| {
            let had = times(was, class, &draft.text);
            desk.sending(&draft, doc, docs::print_of_text(was), had)
        };
        let asked = read(&said!({ "doc": doc, "text": draft.text })).unwrap();
        let added = desk.docs().added(&asked, &desk.hand_of(&draft), &about);
        assert!(added.is_ok(), "{:?}", added.err());
    });
    room.again();
    room.begins(&who);

    assert_eq!(room.body(&doc).matches("Rye").count(), 1);
    assert!(room.texts(&who).is_empty());
}

#[test]
fn a_new_entry_refused_as_it_went_in_stays_held_though_another_puts_the_same_words() {
    let room = room();
    let who = writes();
    let doc = room.doc(SHEET);
    let args = said!({ "to": into(&doc), "text": "Rye", "whenClosed": "keep" });
    let first = held_name(&room, &who, args.clone());
    let other = held_name(&room, &who, args);
    let busy = docs::hold(&paths_of(&room.session).docs()).unwrap();
    assert!(room.saves(&who, PAGE, &first).is_err());
    drop(busy);

    room.saves(&who, PAGE, &other).unwrap();
    room.begins(&who);
    assert_eq!(room.texts(&who), ["Rye"]);

    room.saves(&who, PAGE, &first).unwrap();
    assert_eq!(room.body(&doc).matches("Rye").count(), 2);
    assert!(room.texts(&who).is_empty());
}

fn held_name(room: &Room, who: &Installed, args: Value) -> String {
    let held = room.call(who, PAGE, "drafts.hold", args).unwrap();
    held["draft"].as_str().unwrap().to_owned()
}

#[test]
fn a_draft_over_what_is_there_is_held_for_who_reads_it_and_one_to_add_for_any() {
    let room = room();
    let doc = room.doc(SHEET);
    let bread = room.one(&writes(), &doc, 1);
    let only_writes = Installed {
        api: "1.1.0".to_owned(),
        ..plugin("scribe", Provenance::Loose, &[DOCS])
    };
    let mut reads_days = writes();
    for one in &mut reads_days.granted {
        if one.id == "docs.read" {
            one.reach = Reach::Diary;
        }
    }
    let holds = |who: &Installed, to: Value, print: Option<&str>| {
        room.call(who, PAGE, "drafts.hold", holding(to, print))
    };

    for (to, print) in [
        (of(&doc), ""),
        (in_doc(&doc, &bread.id), ""),
        (in_doc(&doc, "e1"), ""),
    ] {
        for print in [print, room.print(&doc).as_str(), bread.print.as_str()] {
            let args = holding(to.clone(), Some(print));
            let fault = room
                .at(&only_writes, PAGE, |desk| {
                    desk.answered("drafts.hold", &args)
                })
                .map(|_| ())
                .unwrap_err();
            assert_eq!(fault.why, Refused::Denied);
            assert_eq!(fault.data.unwrap()["lacks"]["permission"], "docs.read");
            let held = holds(&reads_days, to.clone(), Some(print));
            assert!(matches!(held, Err(Refused::Missing)), "{to} {held:?}");
        }
    }
    assert!(room.items(&only_writes, PAGE).is_empty());
    assert_eq!(room.body(&doc), SHEET);

    let held = holds(&only_writes, into(&doc), None).unwrap();
    let saved = room.saves(&only_writes, PAGE, held["draft"].as_str().unwrap());
    assert_eq!(saved.unwrap()["answer"], "done");
    assert!(room.body(&doc).contains("words"));
}

#[test]
fn a_draft_waits_while_its_document_is_not_read_and_goes_on_once_it_is_again() {
    let room = room();
    let who = writes();
    let only_writes = Installed {
        api: "1.1.0".to_owned(),
        ..plugin("scribe", Provenance::Loose, &[DOCS])
    };
    let doc = room.doc(SHEET);
    let bread = room.one(&who, &doc, 1);
    let entry = room.holds(&who, PAGE, &doc, &bread, "Rye");
    let whole = SHEET.replace("Loose", "Looser");
    let args = said!({ "to": of(&doc), "text": whole, "print": room.print(&doc) });
    let over = room.call(&who, PAGE, "drafts.hold", args).unwrap();
    let all = [entry.as_str(), over["draft"].as_str().unwrap()];

    for (draft, to) in all.into_iter().zip([in_doc(&doc, &bread.id), of(&doc)]) {
        let more = said!({ "draft": draft, "to": to, "text": "later" });
        let more = room.call(&only_writes, PAGE, "drafts.hold", more);
        assert!(matches!(more, Err(Refused::Missing)), "{more:?}");
        let saved = room.saves(&only_writes, PAGE, draft);
        assert!(matches!(saved, Err(Refused::Missing)), "{saved:?}");
    }
    assert!(room.items(&only_writes, PAGE).is_empty());
    assert_eq!(room.body(&doc), SHEET);

    assert_eq!(room.items(&who, PAGE).len(), 2);
    assert_eq!(room.saves(&who, PAGE, all[1]).unwrap()["answer"], "done");
    assert_eq!(room.saves(&who, PAGE, all[0]).unwrap()["answer"], "done");
    assert_eq!(room.body(&doc), whole.replace("> Bread", "> Rye"));
}
