use std::collections::BTreeSet;
use std::sync::Barrier;

use super::*;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % sides
    }
}

const PAGE: Page<'static> = Page {
    name: "page",
    hand: None,
    shown: None,
    block: None,
};

fn held_as(room: &Room, who: &Installed, page: Page<'_>, args: Value) -> String {
    let one = room.call(who, page, "drafts.hold", args).unwrap();
    one["draft"].as_str().unwrap().to_owned()
}

fn save(room: &Room, who: &Installed, page: Page<'_>, draft: &str) -> Answer {
    room.call(who, page, "drafts.save", said!({ "draft": draft }))
}

fn doc_written_and_cut(room: &Room, who: &Installed, draft: &str) -> bool {
    room.at(who, Page::gone(), |desk| {
        let (draft, _) = desk.found(draft).unwrap();
        let To::Doc { doc } = &draft.to else {
            panic!("not of a document")
        };
        let hand = desk.hand_of(&draft);
        let written = desk.docs().written(doc, &hand, |was| {
            let Landing::Takes(whole) = held_drafts::landing(&draft, Some(was)) else {
                return Err(Refused::Changed.into());
            };
            let whole = docs::settled(&whole);
            desk.sending(&draft, doc, docs::print_of_text(&whole), 0)?;
            Ok(whole)
        });
        written.is_ok()
    })
}

fn new_sent_and_cut(room: &Room, who: &Installed, draft: &str, written: bool) {
    room.at(who, Page::gone(), |desk| {
        let (draft, _) = desk.found(draft).unwrap();
        let To::New {
            kind, title, note, ..
        } = &draft.to
        else {
            panic!("not a new one")
        };
        let mut asked = said!({ "kind": kind, "text": draft.text, "note": note });
        if let Some(title) = title {
            asked["title"] = title.as_str().into();
        }
        let about = |doc: &str, was: &str| {
            let had = times(was, kind, &draft.text);
            desk.sending(&draft, doc, docs::print_of_text(was), had)?;
            match written {
                true => Ok(()),
                false => Err(Fault::from(Refused::Busy)),
            }
        };
        let hand = desk.hand_of(&draft);
        let done = desk.docs().added(&read(&asked).unwrap(), &hand, &about);
        assert_eq!(done.is_ok(), written);
    });
}

fn new_of(kind: &str, note: bool) -> Value {
    match kind {
        "ideas" => said!({ "kind": kind, "title": "Ideas" }),
        _ => said!({ "kind": kind, "note": note }),
    }
}

fn written_by(room: &Room, who: &Installed, doc: &str, body: &str) {
    let args = said!({ "id": doc, "text": body, "print": room.print(doc) });
    let method = tisty_plugin::bridge::Method::DocsUpdate;
    let hand = Hand::default();
    writing::testing::call(&room.session, who, method, &args, &hand, &|| false).unwrap();
}

#[test]
fn a_page_that_saves_while_its_window_closes_writes_its_entry_once() {
    let room = room();
    let who = scribe();
    let mut twice = Vec::new();
    for turn in 0..60 {
        let word = format!("entry{turn:03}");
        let args = said!({ "to": new_of("ideas", false), "text": word });
        let draft = held_as(&room, &who, PAGE, args);
        let start = Barrier::new(2);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                start.wait();
                let _ = save(&room, &who, PAGE, &draft);
            });
            start.wait();
            room.closes(&who, "page");
        });
        let said = room.of_kind("ideas").unwrap().matches(&word).count();
        assert!(said > 0, "{word} is nowhere");
        if said > 1 {
            twice.push(word);
        }
    }
    assert!(twice.is_empty(), "{} of 60 went in twice", twice.len());
}

#[test]
fn a_second_save_right_behind_the_first_writes_nothing_more() {
    let room = room();
    let who = scribe();
    let args = said!({ "to": new_of("ideas", false), "text": "only once" });
    let draft = held_as(&room, &who, PAGE, args);
    new_sent_and_cut(&room, &who, &draft, true);
    save(&room, &who, Page::one("other"), &draft).unwrap();
    let body = room.of_kind("ideas").unwrap();
    assert_eq!(body.matches("only once").count(), 1, "{body}");
}

#[test]
fn what_landed_before_a_cut_and_somebody_took_out_since_does_not_come_back() {
    let mut room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let text = BODY.replace("two", "two\n\nmine");
    let args = said!({ "to": of(&doc), "text": text, "print": room.print(&doc) });
    let draft = held_as(&room, &who, PAGE, args);
    assert!(doc_written_and_cut(&room, &who, &draft));
    assert_eq!(room.body(&doc), text);
    // Before the plugin is looked at in the next run, the person takes it out, here or in another computer.
    room.else_writes(&doc, BODY);
    room.again();
    room.begins(&who);
    assert_eq!(room.body(&doc), BODY);
}

#[test]
fn a_new_entry_that_never_went_in_is_not_taken_for_one_because_a_word_holds_its_letters() {
    let mut room = room();
    let who = scribe();
    let first = said!({ "to": new_of("ideas", false), "text": "first" });
    let first = held_as(&room, &who, PAGE, first);
    save(&room, &who, PAGE, &first).unwrap();
    let args = said!({ "to": new_of("ideas", false), "text": "art" });
    let draft = held_as(&room, &who, PAGE, args);
    new_sent_and_cut(&room, &who, &draft, false);
    let other = plugin("other", Provenance::Loose, &[DOCS, "docs.read"]);
    let theirs = said!({ "to": new_of("ideas", false), "text": "start the party" });
    let theirs = held_as(&room, &other, Page::one("theirs"), theirs);
    save(&room, &other, Page::one("theirs"), &theirs).unwrap();
    room.again();
    room.begins(&who);

    let body = room.of_kind("ideas").unwrap();
    let there = body
        .lines()
        .any(|line| line.trim_start_matches("> ").trim() == "art");
    let held = room.texts(&who).contains(&"art".to_owned());
    assert!(there || held, "`art` is nowhere:\n{body}");
}

#[test]
fn whatever_a_new_entry_says_a_cut_after_it_does_not_write_it_twice() {
    let texts = [
        "plain",
        "  leading and trailing  ",
        "\n\nblank before\n\n\n",
        "a line   \nwith spaces at its end  \n",
        "# A title\n\nwords",
        "## A heading of its own\n\nwords",
        "one\n\n---\n\ntwo",
        "```\nx\n\n\ny\n```",
        "```\nnever closed",
        "- [ ] a\n- [x] b",
        "> quoted\n> words",
        "\ttabbed\n\n    code",
        "one\r\ntwo\r\n\r\nthree",
        "<!-- a remark -->\nwords",
        "| a | b |\n|---|---|\n| 1 | 2 |",
        "one\u{a0}\u{2028}two \u{feff}three",
        "\\# not a title",
        "a\n\n\n\n\nb",
    ];
    let mut twice = Vec::new();
    for kind in ["diary", "note", "ideas"] {
        for text in texts {
            let mut room = room();
            let who = scribe();
            let note = kind == "note";
            let of = if note { "diary" } else { kind };
            let args = said!({ "to": new_of(of, note), "text": text });
            let draft = held_as(&room, &who, PAGE, args);
            new_sent_and_cut(&room, &who, &draft, true);
            let body = room.of_kind(of).unwrap();
            room.again();
            room.begins(&who);
            if room.of_kind(of).unwrap() != body {
                twice.push(format!("{kind}: {text:?}"));
            }
        }
    }
    assert!(twice.is_empty(), "written twice:\n{}", twice.join("\n"));
}

#[test]
fn what_is_typed_once_the_document_is_locked_archived_or_in_the_trash_is_held() {
    let mut lost = Vec::new();
    for how in ["locked", "archived", "in the trash"] {
        let room = room();
        let who = scribe();
        let doc = room.doc(BODY);
        let args = said!({
            "to": of(&doc), "text": BODY.replace("one", "mine"), "print": room.print(&doc),
        });
        let draft = held_as(&room, &who, PAGE, args);
        {
            let mut now = held(&room.session);
            let id = now.state.papers().find(|one| one.file == doc).unwrap().id;
            let op = match how {
                "locked" => Op::DocLock { id },
                "archived" => Op::DocArchive { id },
                _ => Op::DocTrash { id, with: None },
            };
            now.commit(op).unwrap();
        }
        let more = BODY.replace("one", "mine and more");
        let args = said!({
            "to": of(&doc), "text": more, "print": docs::print_of_text(BODY), "draft": draft,
        });
        let answer = room.call(&who, PAGE, "drafts.hold", args);
        let kept = room.drafts.all(&key_of(&whose(&who))).unwrap();
        if !kept.iter().any(|one| one.text == more) {
            lost.push(format!("{how}: {:?}", answer.err()));
        }
    }
    assert!(lost.is_empty(), "the last words are nowhere: {lost:?}");
}

#[test]
fn a_page_of_the_kit_that_goes_on_with_what_was_left_leaves_one_draft() {
    let mut room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let left = BODY.replace("one", "one, left");
    let args = said!({
        "to": of(&doc), "text": left, "print": room.print(&doc), "whenClosed": "keep",
    });
    held_as(&room, &who, PAGE, args);
    room.again();
    room.begins(&who);

    let page = Page::one("next");
    let items = room.call(&who, page, "drafts.get", of(&doc)).unwrap();
    let mine = &items["items"][0];
    let more = mine["text"]
        .as_str()
        .unwrap()
        .replace("left", "left and more");
    let args = said!({
        "to": of(&doc), "text": more, "print": room.print(&doc), "draft": mine["draft"],
    });
    let next = held_as(&room, &who, page, args);
    assert_eq!(room.texts(&who), [more.as_str()]);
    save(&room, &who, page, &next).unwrap();
    assert_eq!(room.body(&doc), more);
    assert!(room.texts(&who).is_empty());
}

#[test]
fn words_already_saved_are_not_written_over_by_what_was_left_before_them() {
    let mut room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let args = said!({
        "to": of(&doc), "text": BODY.replace("one", "one, left"), "print": room.print(&doc),
        "whenClosed": "keep",
    });
    held_as(&room, &who, PAGE, args);
    room.again();
    room.begins(&who);
    for (name, more) in [("next", " and more"), ("last", " again")] {
        let page = Page::one(name);
        let items = room.call(&who, page, "drafts.get", of(&doc)).unwrap();
        let mut args = said!({ "to": of(&doc), "print": room.print(&doc) });
        let text = match items["items"].as_array().unwrap().last() {
            Some(mine) => {
                args["draft"] = mine["draft"].clone();
                mine["text"].as_str().unwrap().to_owned()
            }
            None => room.body(&doc),
        };
        args["text"] = text
            .replacen("one, left", &format!("one, left{more}"), 1)
            .into();
        let draft = held_as(&room, &who, page, args);
        save(&room, &who, page, &draft).unwrap();
        room.closes(&who, name);
    }
    let body = room.body(&doc);
    assert!(
        body.contains("and more"),
        "saved, and written over since:\n{body}"
    );
}

/// Settled says its print is «to send with the next write», and the page was never given the words of the other.
#[test]
fn the_next_words_of_a_page_after_its_save_do_not_take_out_what_another_wrote() {
    let room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let mine = BODY.replace("two", "two, mine");
    let args = said!({ "to": of(&doc), "text": mine, "print": room.print(&doc) });
    let draft = held_as(&room, &who, PAGE, args);
    room.else_writes(&doc, &BODY.replace("one", "one, theirs"));
    let saved = save(&room, &who, PAGE, &draft).unwrap();
    assert_eq!(saved["answer"], "done");

    let more = mine.replace("mine", "mine and more");
    let args = said!({ "to": of(&doc), "text": more, "print": saved["print"] });
    let draft = held_as(&room, &who, PAGE, args);
    save(&room, &who, PAGE, &draft).unwrap();
    let body = room.body(&doc);
    assert!(body.contains("mine and more"), "{body}");
    assert!(body.contains("one, theirs"), "theirs went with it: {body}");
}

#[test]
fn a_page_alone_goes_on_after_its_save_with_the_print_it_had() {
    let room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let print = room.print(&doc);
    for text in ["one, mine", "one, mine and more"] {
        let text = BODY.replace("one", text);
        let args = said!({ "to": of(&doc), "text": text, "print": print });
        let draft = held_as(&room, &who, PAGE, args);
        let saved = save(&room, &who, PAGE, &draft).unwrap();
        assert_eq!(saved["answer"], "done", "{text}");
        assert_eq!(room.body(&doc), text);
    }
}

#[test]
fn a_page_that_goes_on_after_its_save_with_the_print_it_had_still_saves() {
    let room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let print = room.print(&doc);
    let mine = BODY.replace("two", "two, mine");
    let args = said!({ "to": of(&doc), "text": mine, "print": print });
    let draft = held_as(&room, &who, PAGE, args);
    room.else_writes(&doc, &BODY.replace("one", "one, theirs"));
    save(&room, &who, PAGE, &draft).unwrap();

    let more = mine.replace("mine", "mine and more");
    let args = said!({ "to": of(&doc), "text": more, "print": print });
    let draft = held_as(&room, &who, PAGE, args);
    let saved = save(&room, &who, PAGE, &draft).unwrap();
    assert_eq!(saved["answer"], "done");
    let both = more.replace("one", "one, theirs");
    assert_eq!(room.body(&doc), both);
}

#[test]
fn a_page_that_read_the_document_between_two_writes_waits_and_goes_in_with_the_words_it_read() {
    let room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let read = BODY.replace("one", "one a");
    room.else_writes(&doc, &read);
    let print = room.print(&doc);
    room.else_writes(&doc, &BODY.replace("one", "one a b"));
    let args = said!({ "to": of(&doc), "text": read.replace("two", "mine"), "print": print });
    let draft = held_as(&room, &who, PAGE, args);
    let saved = save(&room, &who, PAGE, &draft).unwrap();
    assert_eq!(saved["answer"], "waiting");
    let mine = read.replace("two", "mine");
    assert_eq!(room.texts(&who), [mine.as_str()]);
    let args = said!({ "to": of(&doc), "text": mine, "was": read });
    let draft = held_as(&room, &who, Page::one("knows"), args);
    let saved = save(&room, &who, Page::one("knows"), &draft).unwrap();
    assert_eq!(saved["answer"], "done");
    let both = BODY.replace("one", "one a b").replace("two", "mine");
    assert_eq!(room.body(&doc), both);
}

#[test]
fn a_block_taken_out_does_not_pass_for_the_next_one_that_says_the_same_words() {
    let room = room();
    let who = drawer();
    let doc = room.doc(BOARD);
    let page = Page::over("page", &doc, 0);
    let args = said!({ "to": { "block": "open" }, "text": "two\n" });
    held_as(&room, &who, page, args);
    let less = BOARD.replacen("```board\none\n```\n\n", "", 1);
    room.else_writes(&doc, &less);
    room.closes(&who, "page");
    assert_eq!(room.body(&doc), less);
    let kept = room.drafts.all(&key_of(&whose(&who))).unwrap();
    assert_eq!(
        kept.len(),
        1,
        "the words of the block that is gone went with it"
    );
}

#[test]
fn the_rest_of_an_entry_another_page_saved_is_not_the_whole_of_it_again() {
    let room = room();
    let who = scribe();
    let to = new_of("ideas", false);
    let args = said!({ "to": to, "text": "abc" });
    let draft = held_as(&room, &who, PAGE, args);
    let next = Page::one("next");
    assert_eq!(room.items(&who, next).len(), 1);
    save(&room, &who, PAGE, &draft).unwrap();
    let args = said!({ "to": to, "text": "abc def", "draft": draft });
    let more = held_as(&room, &who, next, args);
    let saved = save(&room, &who, next, &more);
    let body = room.of_kind("ideas").unwrap();
    assert_eq!(body.matches("abc").count(), 1, "{saved:?}\n{body}");
}

#[test]
fn every_byte_nobody_touched_stays_in_the_file() {
    let crlf = |text: &str| text.replace('\n', "\r\n");
    let front = format!("---\ntag: a\n---\n\n{BODY}");
    let cases = [
        ("lf", BODY.to_owned()),
        ("crlf", crlf(BODY)),
        ("bom", format!("\u{feff}{}", crlf(BODY))),
        ("front", crlf(&front)),
        ("mixed", BODY.replacen("one\n\n", "one\r\n\r\n", 1)),
        (
            "mixed in a block",
            "one\r\nother\r\nlast\n\ntwo\n".to_owned(),
        ),
    ];
    let mut wrong = Vec::new();
    for (name, body) in cases {
        let room = room();
        let who = scribe();
        let doc = room.doc("x\n");
        let at = paths_of(&room.session).docs().join(format!("{doc}.md"));
        assert!(at.exists(), "{at:?}");
        std::fs::write(&at, &body).unwrap();
        assert_eq!(room.body(&doc), body);
        let text = body.replace("\r\n", "\n").replacen("one", "one, mine", 1);
        let args = said!({ "to": of(&doc), "text": text, "print": room.print(&doc) });
        let draft = held_as(&room, &who, PAGE, args);
        save(&room, &who, PAGE, &draft).unwrap();
        let now = std::fs::read_to_string(&at).unwrap();
        let wanted = body.replacen("one", "one, mine", 1);
        if now != wanted {
            wrong.push(format!("{name}: {wanted:?}\n  is {now:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_block_of_a_document_that_ends_its_lines_in_two_bytes_goes_in_alone() {
    let room = room();
    let who = drawer();
    let doc = room.doc(&BOARD.replace('\n', "\r\n"));
    let page = Page::over("page", &doc, 1);
    let args = said!({ "to": { "block": "open" }, "text": "mine\nmore" });
    let draft = held_as(&room, &who, page, args);
    let saved = save(&room, &who, page, &draft).unwrap();
    assert_eq!(saved["answer"], "done");
    let wanted = BOARD.replace("two", "mine\nmore").replace('\n', "\r\n");
    assert_eq!(room.body(&doc), wanted);
}

#[test]
fn what_is_typed_while_a_block_goes_in_goes_in_after_it() {
    for (first, more) in [("mine\n", "mine\nmore\n"), ("mine", "mine\nmore")] {
        let room = room();
        let who = drawer();
        let doc = room.doc(BOARD);
        let page = Page::over("page", &doc, 1);
        let args = said!({ "to": { "block": "open" }, "text": first });
        let draft = held_as(&room, &who, page, args);
        room.at(&who, page, |desk| {
            let (going, now) = desk.found(&draft).unwrap();
            let args = said!({ "to": { "block": "open" }, "text": more, "draft": draft });
            held_as(&room, &who, page, args);
            assert!(desk.in_block(&going, now).is_ok());
        });
        room.closes(&who, "page");
        assert_eq!(
            room.body(&doc),
            BOARD.replace("two", "mine\nmore"),
            "{first:?}"
        );
    }
}

#[test]
fn a_block_written_before_a_cut_leaves_no_draft_behind() {
    for text in ["mine\n", "mine"] {
        let mut room = room();
        let who = drawer();
        let doc = room.doc(BOARD);
        let page = Page::over("page", &doc, 1);
        let args = said!({ "to": { "block": "open" }, "text": text });
        let draft = held_as(&room, &who, page, args);
        let file = paths_of(&room.session)
            .plugin_drafts()
            .join(key_of(&whose(&who)))
            .join(format!("{draft}.draft"));
        let whole = BOARD.replace("two", "mine");
        room.at(&who, page, |desk| {
            let (one, _) = desk.found(&draft).unwrap();
            desk.sending(&one, &doc, docs::print_of_text(&whole), 0)
                .unwrap();
        });
        let bytes = std::fs::read(&file).unwrap();
        save(&room, &who, page, &draft).unwrap();
        assert_eq!(room.body(&doc), whole);
        std::fs::write(&file, bytes).unwrap();
        let after = whole.replace("text", "text of somebody else");
        room.else_writes(&doc, &after);
        room.again();
        room.begins(&who);
        assert_eq!(room.body(&doc), after);
        let kept = room.drafts.all(&key_of(&whose(&who))).unwrap();
        assert!(kept.is_empty(), "{text:?} still waits: {:?}", kept[0].text);
    }
}

const START: &str = "p0\n\np1\n\np2\n\np3\n\np4";
const STAYS: &str = "\n\n\n<pre>\nq\n\n\n\nq\n</pre>\n";

struct Sheet {
    who: usize,
    name: String,
    text: String,
    print: String,
    draft: Option<String>,
}

fn flat(text: &str) -> String {
    text.replace("\r\n", "\n")
}

fn words(text: &str) -> BTreeSet<String> {
    let all = text.split_whitespace().filter(|one| one.starts_with('w'));
    all.map(str::to_owned).collect()
}

fn typed(dice: &mut Dice, text: &str, word: &str) -> String {
    let head = text.strip_suffix(STAYS).unwrap();
    let mut parts: Vec<String> = head.split("\n\n").map(str::to_owned).collect();
    let at = dice.roll(parts.len());
    match dice.roll(4) {
        0 => parts.insert(at, word.to_owned()),
        1 => parts[at] = format!("{word} {}", parts[at]),
        _ => parts[at] = format!("{} {word}", parts[at]),
    }
    parts.join("\n\n") + STAYS
}

/// Words are only put in, so each one somebody was told is safe has to be in the document or in a draft, always.
fn crossed(seed: u64, steps: usize) -> Result<(), String> {
    let mut room = room();
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let crlf = seed.is_multiple_of(3);
    let ended = |text: &str| match crlf {
        true => flat(text).replace('\n', "\r\n"),
        false => flat(text),
    };
    let doc = room.doc(&ended(&format!("{START}{STAYS}")));
    let all = ["scribe", "other"].map(|id| plugin(id, Provenance::Loose, &[DOCS, "docs.read"]));
    let mut sheets: Vec<Sheet> = Vec::new();
    let (mut count, mut owed) = (0, BTreeSet::new());
    let mut story = Vec::new();
    for _ in 0..steps {
        let many = sheets.len();
        let at = dice.roll(many.max(1));
        match dice.roll(30) {
            0..4 if many < 4 => sheets.push(opened(&room, &all, &doc, &mut dice, &mut count)),
            _ if many == 0 => sheets.push(opened(&room, &all, &doc, &mut dice, &mut count)),
            0..12 => {
                count += 1;
                let sheet = &mut sheets[at];
                sheet.text = typed(&mut dice, &sheet.text, &format!("w{count:04}"));
                story.push(format!("{} types {:?}", sheet.name, sheet.text));
            }
            12..21 => {
                let sheet = &mut sheets[at];
                let mut args = said!({ "to": of(&doc), "text": sheet.text, "print": sheet.print });
                if let Some(draft) = &sheet.draft {
                    args["draft"] = draft.as_str().into();
                }
                let page = Page::one(&sheet.name);
                let one = room
                    .call(&all[sheet.who], page, "drafts.hold", args)
                    .unwrap();
                owed.extend(words(&sheet.text));
                sheet.draft = one["draft"].as_str().map(str::to_owned);
                if dice.roll(2) == 0 {
                    sheet.text = flat(one["text"].as_str().unwrap());
                    sheet.print = one["print"].as_str().unwrap().to_owned();
                }
                story.push(format!("{} holds {one}", sheet.name));
            }
            21..24 => {
                let sheet = &mut sheets[at];
                let Some(draft) = &sheet.draft else { continue };
                let page = Page::one(&sheet.name);
                let saved = save(&room, &all[sheet.who], page, draft);
                story.push(format!("{} saves {draft}: {saved:?}", sheet.name));
                let body = room.body(&doc);
                if saved.is_ok_and(|one| one["answer"] == "done")
                    && words(&sheet.text).is_subset(&words(&body))
                {
                    sheet.text = flat(&body);
                    sheet.print = docs::print_of_text(&body);
                    sheet.draft = None;
                }
            }
            24..26 => {
                let sheet = sheets.remove(at);
                room.closes(&all[sheet.who], &sheet.name);
                story.push(format!("{} closes", sheet.name));
            }
            26..28 => {
                count += 1;
                let word = format!("w{count:04}");
                let body = typed(&mut dice, &flat(&room.body(&doc)), &word);
                written_by(&room, &all[dice.roll(2)], &doc, &ended(&body));
                owed.insert(word);
                story.push(format!("somebody else writes {body:?}"));
            }
            28 => {
                if let Some(draft) = &sheets[at].draft
                    && room
                        .drafts
                        .one(&key_of(&whose(&all[sheets[at].who])), draft)
                        .is_ok()
                    && dice.roll(2) == 0
                {
                    let landed = doc_written_and_cut(&room, &all[sheets[at].who], draft);
                    story.push(format!("{draft} written {landed}"));
                }
                sheets.clear();
                room.again();
                for who in &all {
                    room.begins(who);
                }
                story.push("cut".into());
            }
            _ => {}
        }
        let body = room.body(&doc);
        let mut there = words(&body);
        for who in &all {
            for one in room.drafts.all(&key_of(&whose(who))).unwrap() {
                there.extend(words(&one.text));
            }
        }
        let lost: Vec<_> = owed.difference(&there).collect();
        let twice = words(&body)
            .into_iter()
            .find(|word| body.matches(word.as_str()).count() > 1);
        let whole = flat(&body).ends_with(STAYS) && body == ended(&body);
        if !lost.is_empty() || twice.is_some() || !whole {
            return Err(format!(
                "{seed}: lost {lost:?}, twice {twice:?}, whole {whole}\n{}\n{body:?}",
                story.join("\n")
            ));
        }
    }
    Ok(())
}

fn opened(room: &Room, all: &[Installed], doc: &str, dice: &mut Dice, count: &mut usize) -> Sheet {
    *count += 1;
    let who = dice.roll(all.len());
    let name = format!("sheet{count}");
    let body = room.body(doc);
    let mut sheet = Sheet {
        who,
        text: flat(&body),
        print: docs::print_of_text(&body),
        draft: None,
        name,
    };
    let left = room.items(&all[who], Page::one(&sheet.name));
    if let Some(one) = left.last().filter(|_| dice.roll(3) > 0) {
        sheet.text = flat(one["text"].as_str().unwrap());
        sheet.print = one["print"].as_str().unwrap().to_owned();
        sheet.draft = one["draft"].as_str().map(str::to_owned);
    }
    sheet
}

#[test]
fn sheets_of_two_plugins_crossing_over_a_real_document_lose_no_word() {
    let mut wrong: Vec<String> = std::thread::scope(|scope| {
        let hands: Vec<_> = (0..4u64)
            .map(|hand| {
                scope.spawn(move || {
                    let mine = (1..=100u64).filter(|seed| seed % 4 == hand);
                    mine.filter_map(|seed| crossed(seed, 60).err())
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        let all = hands.into_iter().flat_map(|one| one.join().unwrap());
        all.collect()
    });
    wrong.sort_by_key(String::len);
    assert!(
        wrong.is_empty(),
        "{} of 100; the shortest: {}",
        wrong.len(),
        wrong[0]
    );
}

#[test]
fn new_entries_held_saved_closed_and_cut_at_random_go_in_once_each() {
    for seed in 1..=24u64 {
        let mut room = room();
        let who = scribe();
        let kind = ["ideas", "diary"][seed as usize % 2];
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut pages: Vec<(String, String, Option<String>)> = Vec::new();
        let (mut count, mut owed) = (0, BTreeSet::new());
        for step in 0..50 {
            if pages.len() < 3 && dice.roll(3) == 0 || pages.is_empty() {
                count += 1;
                pages.push((format!("page{count}"), String::new(), None));
            }
            let at = dice.roll(pages.len());
            let (name, text, draft) = &mut pages[at];
            match dice.roll(10) {
                0..5 => {
                    count += 1;
                    text.push_str(&format!("w{count:04}{}", ["\n", " ", "\n\n"][dice.roll(3)]));
                    let note = kind == "diary" && seed % 4 == 1;
                    let mut args = said!({ "to": new_of(kind, note), "text": text });
                    if let Some(draft) = draft {
                        args["draft"] = draft.as_str().into();
                    }
                    *draft = Some(held_as(&room, &who, Page::one(name), args));
                    owed.extend(words(text));
                }
                5..7 => {
                    if let Some(id) = draft.take() {
                        let saved = save(&room, &who, Page::one(name), &id).unwrap();
                        assert_eq!(saved["answer"], "done", "{seed} {step}");
                        text.clear();
                    }
                }
                7 | 8 => {
                    room.closes(&who, name);
                    pages.remove(at);
                }
                _ => {
                    if let Some(id) = draft {
                        new_sent_and_cut(&room, &who, id, dice.roll(2) == 0);
                    }
                    pages.clear();
                    room.again();
                    room.begins(&who);
                }
            }
            let body = room.of_kind(kind).unwrap_or_default();
            let kept = room.texts(&who).join("\n");
            for word in &owed {
                let (there, held) = (body.matches(word).count(), kept.matches(word).count());
                assert!(
                    there + held == 1,
                    "{seed} {step} {kind}: {word} is {there} times there and {held} held\n{body}"
                );
            }
        }
    }
}

#[test]
fn everybody_at_once_never_waits_for_each_other() {
    let (done, ended) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        let late = ended.recv_timeout(std::time::Duration::from_secs(150));
        if late == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
            eprintln!("they wait for each other");
            std::process::exit(101);
        }
    });
    let room = room();
    let doc = room.doc(&format!("{START}{STAYS}"));
    let who = scribe();
    std::thread::scope(|scope| {
        for hand in 0..4u64 {
            let (room, doc, who) = (&room, &doc, &who);
            scope.spawn(move || {
                let mut dice = Dice(hand + 77);
                for turn in 0..25 {
                    let word = format!("w{hand}{turn:03}");
                    let name = format!("page{hand}");
                    let page = Page::one(&name);
                    let body = room.body(doc);
                    let text = body.replacen("\n\n", &format!("\n\n{word}\n\n"), 1);
                    let print = docs::print_of_text(&body);
                    let args = said!({ "to": of(doc), "text": text, "print": print });
                    let Ok(one) = room.call(who, page, "drafts.hold", args) else {
                        continue;
                    };
                    match dice.roll(4) {
                        0 => drop(room.closes(who, &name)),
                        1 => room.begins(who),
                        2 => drop(room.items(who, page)),
                        _ => drop(save(room, who, page, one["draft"].as_str().unwrap())),
                    }
                }
            });
        }
        let (room, doc) = (&room, &doc);
        scope.spawn(move || {
            let mut dice = Dice(5);
            for turn in 0..25 {
                let _alone = held(&room.session);
                purged(&_alone.paths.clone(), "2020-01-01-none.md");
                drop(_alone);
                let append = said!({ "id": doc, "text": format!("w9{turn:03}") });
                let method = tisty_plugin::bridge::Method::DocsAppend;
                let hand = Hand::default();
                let other = plugin("other", Provenance::Loose, &[DOCS, "docs.read"]);
                let _ =
                    writing::testing::call(&room.session, &other, method, &append, &hand, &|| {
                        false
                    });
                std::thread::sleep(std::time::Duration::from_millis(dice.roll(5) as u64));
            }
        });
    });
    let _ = done.send(());
}

#[test]
fn a_draft_the_plugin_wrote_in_is_never_signed_by_the_person() {
    let who = official();
    let typed = Page {
        hand: Some("diary"),
        ..Page::one("sheet")
    };
    let other = Page::one("other");
    for way in 0..3 {
        let room = room();
        let to = said!({ "kind": "diary" });
        let args = said!({ "to": to, "text": "typed" });
        let draft = held_as(&room, &who, typed, args);
        room.items(&who, other);
        let text = "typed\n\nby the plugin";
        let last = match way {
            0 => held_as(
                &room,
                &who,
                PAGE,
                said!({ "to": to, "text": text, "draft": draft }),
            ),
            1 => held_as(
                &room,
                &who,
                other,
                said!({ "to": to, "text": text, "draft": draft }),
            ),
            _ => {
                let args = said!({ "to": to, "text": text, "draft": draft });
                let one = held_as(&room, &who, other, args);
                held_as(
                    &room,
                    &who,
                    typed,
                    said!({ "to": to, "text": "typed on", "draft": one }),
                )
            }
        };
        let left = room.drafts.closed(|_| true);
        assert!(!left.is_empty());
        for one in room.drafts.all(&key_of(&whose(&who))).unwrap() {
            let hand = one.by.hand.is_some();
            assert!(
                !(hand && one.text.contains("plugin")),
                "{way} {last}: {}",
                one.text
            );
        }
    }
}

fn read_again_after_its_save(room: &Room, who: &Installed) -> (String, String, String) {
    let doc = room.doc(BODY);
    let mine = BODY.replace("two", "two, mine");
    let args = said!({ "to": of(&doc), "text": mine, "print": room.print(&doc) });
    let draft = held_as(room, who, PAGE, args);
    room.else_writes(&doc, &BODY.replace("one", "one, theirs"));
    assert_eq!(save(room, who, PAGE, &draft).unwrap()["answer"], "done");
    let (body, print) = (room.body(&doc), room.print(&doc));
    assert!(body.contains("one, theirs") && body.contains("two, mine"));
    room.drafts
        .read_again(&key_of(&whose(who)), PAGE.name, &print);
    (doc, body, print)
}

#[test]
fn a_page_that_reads_the_document_again_after_its_save_writes_over_what_it_read() {
    let room = room();
    let who = scribe();
    let (doc, body, print) = read_again_after_its_save(&room, &who);
    let text = body.replace("theirs", "theirs and mine too");
    let args = said!({ "to": of(&doc), "text": text, "print": print });
    let draft = held_as(&room, &who, PAGE, args);
    let saved = save(&room, &who, PAGE, &draft).unwrap();
    assert_eq!(saved["answer"], "done");
    assert_eq!(room.body(&doc), text);
}

#[test]
fn what_the_person_takes_out_after_reading_it_again_stays_out() {
    let room = room();
    let who = scribe();
    let (doc, body, print) = read_again_after_its_save(&room, &who);
    let text = body.replace("one, theirs", "one");
    let args = said!({ "to": of(&doc), "text": text, "print": print });
    let draft = held_as(&room, &who, PAGE, args);
    let saved = save(&room, &who, PAGE, &draft).unwrap();
    assert_eq!(saved["answer"], "done");
    assert_eq!(room.body(&doc), text, "it said done");
}

#[test]
fn a_document_read_before_the_save_of_a_page_leaves_what_it_saved_in_place() {
    let room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let before = room.print(&doc);
    let mine = BODY.replace("two", "two, mine");
    let args = said!({ "to": of(&doc), "text": mine, "print": before });
    let draft = held_as(&room, &who, PAGE, args);
    room.else_writes(&doc, &BODY.replace("one", "one, theirs"));
    let saved = save(&room, &who, PAGE, &draft).unwrap();
    room.drafts
        .read_again(&key_of(&whose(&who)), PAGE.name, &before);

    let more = mine.replace("mine", "mine and more");
    let args = said!({ "to": of(&doc), "text": more, "print": saved["print"] });
    let draft = held_as(&room, &who, PAGE, args);
    save(&room, &who, PAGE, &draft).unwrap();
    assert_eq!(room.body(&doc), more.replace("one", "one, theirs"));
}

/// `history` takes the lock of the documents while a copy of an old Tisty is still to be moved into it.
#[test]
fn a_save_and_a_start_go_through_with_copies_of_an_old_tisty_still_there() {
    let mut room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let originals = |room: &Room| {
        let at = paths_of(&room.session).data().join("originals");
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join(&doc), "older\n").unwrap();
    };
    let text = BODY.replace("two", "two\n\nmine");
    let args = said!({ "to": of(&doc), "text": text, "print": room.print(&doc) });
    let draft = held_as(&room, &who, PAGE, args);
    originals(&room);
    assert!(doc_written_and_cut(&room, &who, &draft));
    room.else_writes(&doc, BODY);
    originals(&room);
    room.again();
    let started = std::time::Instant::now();
    room.begins(&who);
    assert_eq!(room.body(&doc), BODY);

    let args = said!({ "to": of(&doc), "text": text, "print": room.print(&doc) });
    let draft = held_as(&room, &who, PAGE, args);
    originals(&room);
    assert_eq!(save(&room, &who, PAGE, &draft).unwrap()["answer"], "done");
    assert!(started.elapsed() < std::time::Duration::from_secs(4));
    let left = paths_of(&room.session).data().join("originals").join(&doc);
    assert!(
        !left.exists(),
        "nothing was moved, so the lock was never asked for"
    );
}

#[test]
fn what_went_in_a_text_with_no_last_line_end_and_was_taken_out_stays_out() {
    let mut room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let at = paths_of(&room.session).docs().join(&doc);
    std::fs::write(&at, BODY.trim_end()).unwrap();
    let text = format!("{}\n\nmine", BODY.trim_end());
    let args = said!({ "to": of(&doc), "text": text, "print": room.print(&doc) });
    let draft = held_as(&room, &who, PAGE, args);
    let sent = room.drafts.one(&key_of(&whose(&who)), &draft).unwrap();
    let file = paths_of(&room.session)
        .plugin_drafts()
        .join(key_of(&whose(&who)))
        .join(format!("{draft}.draft"));
    room.at(&who, PAGE, |desk| {
        let print = docs::print_of_text(&docs::settled(&text));
        desk.sending(&sent, &doc, print, 0).unwrap();
    });
    let cut = std::fs::read(&file).unwrap();
    save(&room, &who, PAGE, &draft).unwrap();
    assert_eq!(room.body(&doc), docs::settled(&text));
    std::fs::write(&file, cut).unwrap();
    room.else_writes(&doc, BODY);
    room.again();
    room.begins(&who);
    assert_eq!(room.body(&doc), BODY);
}

#[test]
fn what_is_typed_during_a_save_and_after_it_does_not_take_out_what_another_wrote() {
    let room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let print = room.print(&doc);
    let mine = BODY.replace("two", "two, mine");
    let hold = |text: &str, print: &str, draft: Option<&str>| {
        let mut args = said!({ "to": of(&doc), "text": text, "print": print });
        if let Some(draft) = draft {
            args["draft"] = draft.into();
        }
        held_as(&room, &who, PAGE, args)
    };
    let draft = hold(&mine, &print, None);
    room.else_writes(&doc, &BODY.replace("one", "one, theirs"));
    let sent = room.drafts.one(&key_of(&whose(&who)), &draft).unwrap();
    assert!(doc_written_and_cut(&room, &who, &draft));
    let during = mine.replace("mine", "mine and more");
    hold(&during, &print, Some(&draft));
    room.at(&who, PAGE, |desk| desk.kept.landed(&sent, None));

    let after = mine.replace("mine", "mine and more yet");
    hold(&after, &room.print(&doc), Some(&draft));
    assert_eq!(save(&room, &who, PAGE, &draft).unwrap()["answer"], "done");
    assert_eq!(room.body(&doc), after.replace("one", "one, theirs"));
}

#[path = "drafts_shared_test.rs"]
mod shared;
