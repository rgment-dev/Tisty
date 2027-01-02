use std::path::PathBuf;

use serde_json::{Value, json};

use super::*;
use crate::linked::tests::linked_folder;
use crate::mirror::keys::tests::Says;
use crate::mirror::{
    Answer, Calling, Earlier, Finish, Form, Keys, Line, Pause, Side, Spot, Stood, Ways, foresee,
    foresee_let_go, let_go_agreed, round,
};
use crate::pieces::Made;

pub const HERE: &str = "dev_here";
const OUT: Ways = Ways {
    out: true,
    back: false,
};
pub const THEME: (Kind, &str) = (Kind::Key, "theme");
pub const LIST: (Kind, &str) = (Kind::Item, "list");
const RULE: (Kind, &str) = (Kind::Line, "export A");

pub const SETTINGS: &str =
    "{\n  // mine\n  \"size\": 12,\n  \"list\": [\n    \"mine\" // why\n  ]\n}\n";
const NOTES: &str = "# Title\n\nwords of mine\n";

fn piece((kind, at): (Kind, &str)) -> Piece {
    Piece {
        kind,
        at: at.to_owned(),
    }
}

pub struct One {
    doc: &'static str,
    from: &'static str,
    file: String,
    part: Option<Piece>,
    words: String,
    paused: bool,
}

/// Some words that called already what the pieces call.
#[derive(Debug)]
pub struct Old {
    pub said: &'static str,
    pub goes: Result<(), Why>,
}

impl Earlier for Old {
    fn without(&self, _: &str, _: &Path, text: &str, _: &[Line]) -> Result<Option<String>, Why> {
        match text.contains(self.said) {
            true => self.goes.map(|()| Some(text.replacen(self.said, "", 1))),
            false => Ok(None),
        }
    }
}

pub struct Room {
    _dir: tempfile::TempDir,
    pub home: PathBuf,
    pub root: PathBuf,
    pub all: Vec<One>,
    form: Form,
    pub ways: Ways,
    keys: Option<Says>,
    pub earlier: Option<Old>,
}

fn files_in(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut all = BTreeMap::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for one in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            match one.path().is_dir() {
                true => folders.push(one.path()),
                false => {
                    drop(all.insert(one.path(), std::fs::read(one.path()).unwrap_or_default()))
                }
            }
        }
    }
    all
}

pub struct Then<F: FnMut()>(pub Option<F>);

impl<F: FnMut()> Desk for Then<F> {
    fn named(&self, doc: &str) -> Option<String> {
        Some(format!("the {doc}"))
    }

    fn bring(&mut self, _: &str, _: &str, _: &str) -> Result<(), Why> {
        Err(Why::Failed)
    }

    fn stands(&mut self, _: &str, _: &str, _: &Path) -> Result<(), Why> {
        if let Some(mut does) = self.0.take() {
            does();
        }
        Ok(())
    }
}

pub fn room() -> Room {
    let dir = tempfile::tempdir().unwrap();
    let (home, root) = (dir.path().join("mirrors"), dir.path().join("out"));
    std::fs::create_dir_all(&root).unwrap();
    Room {
        _dir: dir,
        home,
        root,
        all: Vec::new(),
        form: Form::default(),
        ways: OUT,
        keys: None,
        earlier: None,
    }
}

impl Room {
    pub fn part(&mut self, doc: &'static str, file: &str, part: (Kind, &str), words: &str) {
        self.thing(doc, file, Some(piece(part)), words);
    }

    pub fn thing(&mut self, doc: &'static str, file: &str, part: Option<Piece>, words: &str) {
        self.all.push(One {
            doc,
            from: "m/out",
            file: file.to_owned(),
            part,
            words: words.to_owned(),
            paused: false,
        });
    }

    fn one(&mut self, doc: &str) -> &mut One {
        self.all.iter_mut().find(|one| one.doc == doc).unwrap()
    }

    fn says(&mut self, doc: &str, words: &str) {
        self.one(doc).words = words.to_owned();
    }

    pub fn file(&self, name: &str, words: &str) {
        std::fs::write(self.root.join(name), words).unwrap();
    }

    pub fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.root.join(name)).unwrap()
    }

    pub fn there(&self, name: &str) -> bool {
        self.root.join(name).exists()
    }

    fn things(&self) -> Vec<Thing<'_>> {
        self.all
            .iter()
            .map(|one| Thing {
                from: one.from,
                doc: one.doc,
                words: &one.words,
                root: &self.root,
                at: self.root.join(&one.file),
                form: &self.form,
                ways: self.ways,
                asks: Ways::default(),
                others: false,
                elsewhere: false,
                first: false,
                paused: one.paused,
                partly: false,
                keys: self.keys.as_ref().map(|one| one as &dyn Keys),
                calling: (self.earlier.as_ref().filter(|_| one.doc == "item")).map(|earlier| {
                    Calling {
                        lines: &[],
                        earlier,
                    }
                }),
                short: Ways::default(),
                born: Finish::default(),
                shaped: None,
                plain: false,
                part: one.part.as_ref(),
                comes: None,
            })
            .collect()
    }

    pub fn stood_with(&self, desk: &mut impl Desk) -> Vec<Stood> {
        let mut book = self.open();
        round(&self.home, &mut book, &self.things(), desk)
    }

    /// Each one is also foreseen first, which has to say the same of every piece and leave all as it was.
    pub fn round(&self) -> Vec<Act> {
        let disk = || (files_in(&self.home), files_in(&self.root));
        let before = disk();
        let seen = foresee(&self.home, &self.open(), &self.things());
        assert_eq!(disk(), before, "to foresee moves nothing");
        let told = self.stood_with(&mut Then(None::<fn()>));
        let of_seen = seen
            .iter()
            .map(|one| (&one.doc, &one.at, &one.part, one.act));
        let of_told = told
            .iter()
            .map(|one| (&one.doc, &one.at, &one.part, one.act));
        let (of_seen, of_told): (Vec<_>, Vec<_>) = (of_seen.collect(), of_told.collect());
        assert_eq!(of_seen, of_told);
        told.into_iter().map(|one| one.act).collect()
    }

    fn round_while(&self, does: impl FnMut()) -> Vec<Act> {
        let told = self.stood_with(&mut Then(Some(does)));
        told.into_iter().map(|one| one.act).collect()
    }

    pub fn open(&self) -> Book {
        Book::open(&self.home, HERE).unwrap()
    }

    pub fn change(&self, how: impl FnOnce(&mut Book)) {
        Book::change(&self.home, HERE, how).unwrap();
    }

    pub fn taken(&self, doc: &str) -> Vec<Result<bool, Why>> {
        let mut book = self.open();
        let was = book.clone();
        book.taken_up(&self.home);
        let rows: Vec<Row> = book
            .clone()
            .rows()
            .filter(|row| row.doc == doc && row.part.is_some())
            .cloned()
            .collect();
        let told = rows
            .iter()
            .map(|row| take_away(&self.home, &mut book, &self.root, row))
            .collect();
        if book != was {
            book.settle(&self.home, &was).unwrap();
        }
        told
    }

    fn row(&self, doc: &str) -> Option<Row> {
        self.open().rows().find(|row| row.doc == doc).cloned()
    }

    fn made(&self, doc: &str) -> Option<Made> {
        self.row(doc)?.part?.left.made
    }

    fn answer(&self, doc: &str, there: Option<&str>) {
        let one = self.all.iter().find(|one| one.doc == doc).unwrap();
        let at = self.root.join(&one.file);
        let answer = Answer {
            keep: Side::Doc,
            here: printed(one.words.trim().as_bytes()),
            there: there.map(|said| printed(said.as_bytes())),
            anew: false,
        };
        self.change(|book| book.answer(Spot::of(&at, one.part.as_ref(), doc), answer));
    }

    /// The person's yes to what is foreseen, as whoever shows it to them says it.
    fn agrees(&self, doc: &str) {
        let seen = foresee(&self.home, &self.open(), &self.things());
        let seen = seen.into_iter().find(|one| one.doc == doc).unwrap();
        let answer = Answer {
            keep: Side::Doc,
            here: seen.here.unwrap(),
            there: seen.there,
            anew: false,
        };
        let spot = Spot::of(&seen.at, seen.part.as_ref(), doc);
        self.change(|book| book.answer(spot, answer));
    }

    fn book_json(&self) -> Option<Vec<u8>> {
        std::fs::read(self.home.join("book.json")).ok()
    }

    fn restore_book(&self, was: Option<&[u8]>) {
        match was {
            Some(was) => std::fs::write(self.home.join("book.json"), was).unwrap(),
            None => std::fs::remove_file(self.home.join("book.json")).unwrap(),
        }
    }

    fn begin(&self, row: &Row, kept: Option<Row>, was: &str, after: &str) {
        let mut book = self.open();
        let before = match book.bare(&row.at) {
            Some(bare) => bare.was.clone(),
            None => Some(printed(was.as_bytes())),
        };
        let one = Begun {
            at: row.at.clone(),
            key: row.spot().key(),
            also: Vec::new(),
            row: kept,
            file: Some(printed(after.as_bytes())),
            bare: Some(Bare {
                was: before,
                now: printed(after.as_bytes()),
            }),
        };
        book.begin(&self.home, one, was).unwrap();
    }

    fn nothing_begun(&self) -> bool {
        let said = self.book_json().unwrap_or_default();
        !String::from_utf8(said).unwrap().contains("\"begun\"")
    }
}

fn keeps(was: &str, now: &str) -> bool {
    let mut now = now.bytes();
    was.bytes().all(|one| now.any(|other| other == one))
}

fn crlf(text: &str) -> String {
    text.replace('\n', "\r\n")
}

fn three(settings: &str, notes: &str) -> Room {
    let mut room = room();
    room.file("s.json", settings);
    room.file("n.md", notes);
    room.part("item", "s.json", LIST, "{\n  \"a\": 1\n}");
    room.part("key", "s.json", THEME, "\"dark\"");
    room.part("line", "n.md", RULE, "export A=1");
    room
}

#[test]
fn a_piece_is_asked_about_for_its_own_password_and_not_for_one_beside_it() {
    let beside = NOTES.replace("words of mine", "ghp_FAKEsecretTOKEN1234567890abcdefgh");
    let mut room = room();
    room.file("n.md", &beside);
    room.part("line", "n.md", RULE, "export A=1");
    assert_eq!(room.round(), [Act::Write]);
    let was = room.read("n.md");
    room.says("line", "export A=ghp_OTHERsecretTOKEN234567890abcdef");
    assert_eq!(room.round(), [Act::Wait(Why::Keys)]);
    assert_eq!(room.read("n.md"), was);
    room.keys = Some(Says(Ok(())));
    assert_eq!(room.round(), [Act::Write]);
}

#[test]
fn a_piece_goes_in_and_changes_without_moving_another_byte() {
    for (settings, notes) in [
        (SETTINGS.to_owned(), NOTES.to_owned()),
        (crlf(SETTINGS), crlf(NOTES)),
    ] {
        let mut room = three(&settings, &notes);
        assert_eq!(room.round(), [Act::Write; 3]);
        let (json, md) = (room.read("s.json"), room.read("n.md"));
        assert!(keeps(&settings, &json), "{json:?}");
        assert!(
            md.starts_with(&notes) && md.contains("export A=1"),
            "{md:?}"
        );
        for text in [&json, &md] {
            let windows = settings.contains('\r');
            let ends = text.matches("\r\n").count();
            assert_eq!(
                ends,
                if windows {
                    text.matches('\n').count()
                } else {
                    0
                }
            );
        }
        assert_eq!(room.round(), [Act::Rest; 3]);
        assert_eq!(
            (room.read("s.json"), room.read("n.md")),
            (json.clone(), md.clone())
        );
        room.says("key", "\"light\"");
        room.says("line", "export A=2");
        room.says("item", "{\n  \"a\": 2\n}");
        assert_eq!(room.round(), [Act::Write; 3]);
        let next = json.replace("\"dark\"", "\"light\"");
        assert_eq!(room.read("s.json"), next.replace("\"a\": 1", "\"a\": 2"));
        assert_eq!(room.read("n.md"), md.replace("A=1", "A=2"));
    }
}

#[test]
fn items_of_two_documents_share_a_list_and_a_key_of_two_waits_for_a_choice() {
    let mut room = room();
    room.file("s.json", SETTINGS);
    room.part("a", "s.json", LIST, "\"one\"");
    room.part("b", "s.json", LIST, "\"two\"");
    assert_eq!(room.round(), [Act::Write; 2]);
    let both = room.read("s.json");
    assert!(both.contains("\"one\"") && both.contains("\"two\""));
    room.part("c", "s.json", THEME, "\"c\"");
    room.part("d", "s.json", THEME, "\"d\"");
    let two = Act::Wait(Why::Two);
    assert_eq!(room.round(), [Act::Rest, Act::Rest, two, two]);
    assert_eq!(room.read("s.json"), both);
    let (at, key) = (room.root.join("s.json"), piece(THEME));
    room.change(|book| book.choose(Spot::of(&at, Some(&key), ""), "d", ["c"]));
    assert_eq!(room.round(), [Act::Rest, Act::Rest, two, Act::Write]);
    assert!(room.read("s.json").contains("\"theme\": \"d\""));
}

#[test]
fn what_was_there_already_is_only_noted_and_never_changed_or_taken() {
    let settings = "{\n  \"theme\": \"dark\",\n  \"list\": [\"a\"]\n}\n";
    let notes = "export A=1\n";
    let mut room = room();
    room.file("s.json", settings);
    room.file("n.md", notes);
    room.part("key", "s.json", THEME, "\"dark\"");
    room.part("item", "s.json", LIST, "\"a\"");
    room.part("line", "n.md", RULE, "export A=1");
    assert_eq!(room.round(), [Act::Note; 3]);
    for doc in ["key", "item", "line"] {
        assert_eq!(room.made(doc), None, "{doc}");
    }
    room.says("key", "\"light\"");
    room.says("item", "\"b\"");
    room.says("line", "export A=2");
    assert_eq!(room.round(), [Act::Wait(Why::Stranger); 3]);
    for doc in ["key", "item", "line"] {
        assert_eq!(room.taken(doc), [Ok(false)], "{doc}");
        assert_eq!(room.row(doc), None, "{doc}");
    }
    assert_eq!(
        (room.read("s.json").as_str(), room.read("n.md").as_str()),
        (settings, notes)
    );
}

#[test]
fn a_line_only_noted_that_the_person_takes_out_is_not_put_back() {
    let mut room = room();
    room.file("n.md", "- mine\nexport A=1\n");
    room.part("line", "n.md", RULE, "export A=1");
    assert_eq!(room.round(), [Act::Note]);
    room.file("n.md", "- mine\n");
    for _ in 0..2 {
        assert_eq!(room.round(), [Act::Wait(Why::Gone)]);
        assert_eq!(room.read("n.md"), "- mine\n");
    }
}

#[test]
fn a_value_of_somebody_else_is_never_written_over_even_with_a_yes() {
    let settings = "{\n  \"theme\": \"mine\"\n}\n";
    let notes = "export A=mine\n";
    let mut room = room();
    room.file("s.json", settings);
    room.file("n.md", notes);
    room.part("key", "s.json", THEME, "\"dark\"");
    room.part("line", "n.md", RULE, "export A=1");
    assert_eq!(room.round(), [Act::Wait(Why::Stranger); 2]);
    room.answer("key", Some("\"mine\""));
    room.answer("line", Some("export A=mine"));
    assert_eq!(room.round(), [Act::Wait(Why::Stranger); 2]);
    assert_eq!(
        (room.read("s.json").as_str(), room.read("n.md").as_str()),
        (settings, notes)
    );
}

#[test]
fn a_piece_the_person_edited_waits_until_they_say_yes_to_those_words() {
    for (file, start, part, first, edit, next) in [
        (
            "s.json",
            SETTINGS,
            THEME,
            "\"dark\"",
            "\"ours\"",
            "\"light\"",
        ),
        (
            "n.md",
            NOTES,
            RULE,
            "export A=1",
            "export A=7",
            "export A=2",
        ),
    ] {
        let mut room = room();
        room.file(file, start);
        room.part("a", file, part, first);
        assert_eq!(room.round(), [Act::Write]);
        let edited = room.read(file).replace(first, edit);
        room.file(file, &edited);
        assert_eq!(room.round(), [Act::Wait(Why::OnlyOut)]);
        assert_eq!(room.taken("a"), [Err(Why::Behind)]);
        room.says("a", next);
        assert_eq!(room.round(), [Act::Wait(Why::Both)]);
        assert_eq!(room.read(file), edited);
        room.answer("a", Some(edit));
        assert_eq!(room.round(), [Act::Write]);
        assert_eq!(room.read(file), edited.replace(edit, next));
        assert_eq!(room.taken("a"), [Ok(true)]);
        assert_eq!(room.read(file), start);
    }
}

#[test]
fn an_edited_item_of_a_list_is_not_taken() {
    let mut room = room();
    room.file("s.json", SETTINGS);
    room.part("a", "s.json", LIST, "\"ours\"");
    room.round();
    let edited = room.read("s.json").replace("\"ours\"", "\"theirs\"");
    room.file("s.json", &edited);
    assert_eq!(room.taken("a"), [Err(Why::Behind)]);
    assert_eq!(room.round(), [Act::Wait(Why::Gone)]);
    assert_eq!(room.read("s.json"), edited);
}

#[test]
fn a_piece_removed_by_hand_is_written_again_only_with_a_yes() {
    for (file, start, part, words) in [
        ("s.json", SETTINGS, THEME, "\"dark\""),
        ("s.json", SETTINGS, LIST, "\"ours\""),
        ("n.md", NOTES, RULE, "export A=1"),
    ] {
        let mut room = room();
        room.file(file, start);
        room.part("a", file, part, words);
        room.round();
        let put = room.read(file);
        room.file(file, start);
        assert_eq!(room.round(), [Act::Wait(Why::Gone)], "{part:?}");
        assert_eq!(room.read(file), start);
        room.answer("a", None);
        assert_eq!(room.round(), [Act::Write], "{part:?}");
        assert_eq!(room.read(file), put);
    }
}

const FOUR: [(&str, (Kind, &str), &str); 4] = [
    ("v", (Kind::Key, "version"), "1"),
    ("i", LIST, "\"ours\""),
    ("n", (Kind::Key, "tool.name"), "\"t\""),
    ("k", (Kind::Key, "tool.kind"), "\"k\""),
];

fn orders(all: &[&'static str]) -> Vec<Vec<&'static str>> {
    if all.len() < 2 {
        return vec![all.to_vec()];
    }
    let mut out = Vec::new();
    for (nth, one) in all.iter().enumerate() {
        let mut rest = all.to_vec();
        rest.remove(nth);
        for mut order in orders(&rest) {
            order.insert(0, one);
            out.push(order);
        }
    }
    out
}

type Set = [(&'static str, (Kind, &'static str), &'static str)];

fn after_letting_go(start: Option<&str>, set: &Set, order: &[&str]) -> Option<String> {
    let mut room = room();
    if let Some(start) = start {
        room.file("s.json", start);
    }
    for (doc, part, words) in set {
        room.part(doc, "s.json", *part, words);
    }
    assert_eq!(room.round(), vec![Act::Write; set.len()], "{start:?}");
    for doc in order {
        assert!(room.there("s.json"), "{order:?} before {doc}");
        assert_eq!(room.taken(doc), [Ok(true)], "{start:?} {order:?}");
    }
    room.there("s.json").then(|| room.read("s.json"))
}

fn left_by_any_order(set: &Set) -> Vec<String> {
    let docs: Vec<&'static str> = set.iter().map(|one| one.0).collect();
    orders(&docs)
        .iter()
        .filter_map(|order| {
            after_letting_go(None, set, order).map(|left| format!("{order:?} {left:?}"))
        })
        .collect()
}

#[test]
fn a_file_tisty_made_goes_with_its_last_piece_in_any_order() {
    let wrong = left_by_any_order(&FOUR);
    assert!(
        wrong.is_empty(),
        "{} orders leave a file:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn a_file_tisty_made_for_a_key_and_an_item_goes_with_whichever_is_last() {
    let wrong = left_by_any_order(&FOUR[..2]);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_file_that_was_there_gets_its_very_bytes_back_and_is_never_removed() {
    let tabs = "\u{feff}{\n\t\"size\": 12\n}";
    let mut wrong = Vec::new();
    for start in [
        "",
        "{}\n",
        tabs,
        &crlf(SETTINGS),
        "{\"size\":1,\"list\":[]}",
    ] {
        for order in orders(&["v", "i", "n", "k"]) {
            let left = after_letting_go(Some(start), &FOUR, &order);
            if left.as_deref() != Some(start) {
                wrong.push(format!("{start:?} {order:?} -> {left:?}"));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

struct Cut {
    room: Room,
    row: Row,
    before: Option<Vec<u8>>,
    after: String,
}

fn cut() -> Cut {
    let mut room = room();
    room.file("s.json", SETTINGS);
    room.part("a", "s.json", THEME, "\"dark\"");
    let before = room.book_json();
    room.round();
    let (row, after) = (room.row("a").unwrap(), room.read("s.json"));
    room.restore_book(before.as_deref());
    Cut {
        room,
        row,
        before,
        after,
    }
}

#[test]
fn a_piece_written_right_before_a_cut_is_still_known_as_ours() {
    let Cut {
        room, row, after, ..
    } = cut();
    room.begin(&row, Some(row.clone()), SETTINGS, &after);
    assert_eq!(room.round(), [Act::Rest]);
    assert!(room.made("a").is_some() && room.nothing_begun());
    assert_eq!(room.taken("a"), [Ok(true)]);
    assert_eq!(room.read("s.json"), SETTINGS);
}

#[test]
fn a_piece_noted_but_never_landed_is_written_by_the_next_round() {
    let Cut {
        room,
        row,
        before,
        after,
    } = cut();
    assert_eq!(before, None);
    room.file("s.json", SETTINGS);
    room.begin(&row, Some(row.clone()), SETTINGS, &after);
    assert_eq!(room.round(), [Act::Write]);
    assert_eq!(room.read("s.json"), after);
    assert!(room.made("a").is_some() && room.nothing_begun());
}

#[test]
fn a_cut_piece_stays_ours_when_another_one_of_its_file_is_written_first() {
    let mut room = room();
    room.file("s.json", SETTINGS);
    room.part("a", "s.json", LIST, "\"one\"");
    room.round();
    room.part("b", "s.json", THEME, "\"dark\"");
    let before = room.book_json();
    room.round();
    let (row, after) = (room.row("b").unwrap(), room.read("s.json"));
    room.restore_book(before.as_deref());
    room.begin(&row, Some(row.clone()), SETTINGS, &after);
    room.says("a", "\"uno\"");
    let told = room.round();
    assert!(room.made("b").is_some(), "{told:?}");
}

#[test]
fn a_cut_piece_whose_document_moved_on_is_still_taken_away() {
    let Cut {
        mut room,
        row,
        after,
        ..
    } = cut();
    room.begin(&row, Some(row.clone()), SETTINGS, &after);
    room.one("a").part = Some(piece((Kind::Key, "color")));
    let told = room.round();
    let now = room.read("s.json");
    assert!(!now.contains("\"theme\""), "{told:?} {now:?}");
}

fn two_taken(start: &str, cut: bool, through_round: bool) -> Option<String> {
    let mut room = room();
    if !start.is_empty() {
        room.file("s.json", start);
    }
    room.part("n", "s.json", (Kind::Key, "tool.name"), "\"t\"");
    room.part("k", "s.json", (Kind::Key, "tool.kind"), "\"k\"");
    room.round();
    let row = room.row("n").unwrap();
    let before = room.book_json().unwrap();
    let put = room.read("s.json");
    assert_eq!(room.taken("n"), [Ok(true)]);
    if cut {
        let after = room.read("s.json");
        room.restore_book(Some(&before));
        room.begin(&row, None, &put, &after);
        if through_round {
            room.all.retain(|one| one.doc == "k");
            assert_eq!(room.round(), [Act::Rest]);
        }
        assert_eq!(room.taken("n"), []);
        assert!(room.row("n").is_none() && room.nothing_begun());
        assert_eq!(room.read("s.json"), after);
    }
    assert_eq!(room.taken("k"), [Ok(true)]);
    room.there("s.json").then(|| room.read("s.json"))
}

#[test]
fn a_cut_while_taking_away_is_finished_and_the_heirs_keep_what_they_inherit() {
    for start in ["", "{}\n", SETTINGS] {
        let whole = two_taken(start, false, false);
        assert!(!whole.as_deref().is_some_and(|one| one.contains("tool")));
        for through_round in [false, true] {
            assert_eq!(two_taken(start, true, through_round), whole, "{start:?}");
        }
    }
}

#[test]
fn after_a_backup_a_piece_is_still_ours_and_a_changed_document_waits() {
    for (part, first, next) in [(THEME, "\"dark\"", "\"light\""), (LIST, "\"a\"", "\"b\"")] {
        let mut room = room();
        room.file("s.json", SETTINGS);
        room.part("a", "s.json", part, first);
        room.round();
        let (put, made) = (room.read("s.json"), room.made("a"));
        room.change(Book::forget_bases);
        assert_eq!(room.made("a"), made);
        room.says("a", next);
        assert_eq!(room.round(), [Act::Wait(Why::Both)], "{part:?}");
        assert_eq!(room.read("s.json"), put);
        room.says("a", first);
        assert_eq!(room.round(), [Act::Note]);
        assert_eq!((room.read("s.json"), room.made("a")), (put, made));
        assert_eq!(room.taken("a"), [Ok(true)]);
        assert_eq!(room.read("s.json"), SETTINGS);
    }
}

#[test]
fn a_backup_that_comes_back_during_a_round_loses_nothing_and_writes_over_nothing() {
    let mut room = room();
    room.file("s.json", SETTINGS);
    room.part("a", "s.json", THEME, "\"dark\"");
    room.round();
    room.says("a", "\"light\"");
    room.part("b", "s.json", LIST, "\"ours\"");
    room.all.reverse();
    let home = room.home.clone();
    let told = room.round_while(|| {
        Book::change(&home, HERE, Book::forget_bases).unwrap();
    });
    assert_eq!(told, [Act::Write, Act::Wait(Why::Moving)]);
    let now = room.read("s.json");
    assert!(now.contains("\"dark\"") && now.contains("\"ours\""));
    assert!(room.made("a").is_some() && room.made("b").is_some());
    assert!(room.nothing_begun());
    assert_eq!(room.round(), [Act::Note, Act::Wait(Why::Both)]);
    assert_eq!(room.read("s.json"), now);
}

#[test]
fn a_covered_mark_stops_a_piece_only_when_it_is_in_the_piece() {
    use crate::veiled::{Hides, Seal, holds_a_mark, veiled};
    let token = "API_TOKEN=ghp_FAKEsecretTOKEN1234567890abcdefgh";
    let covered = veiled(token, Hides::Known, &Seal::new([0; 32], "x")).text;
    assert!(holds_a_mark(&covered), "{covered}");
    let mut room = room();
    let notes = format!("{covered}\n");
    room.file("n.md", &notes);
    room.part("a", "n.md", RULE, "export A=1");
    assert_eq!(room.round(), [Act::Write]);
    let put = room.read("n.md");
    room.file("o.md", "");
    room.part("b", "o.md", (Kind::Line, "API_TOKEN"), &covered);
    assert_eq!(room.round(), [Act::Rest, Act::Wait(Why::Covered)]);
    assert_eq!((room.read("n.md"), room.read("o.md")), (put, String::new()));
}

fn whole_and_part() -> Room {
    let mut room = room();
    room.thing("w", "s.json", None, "{\"whole\": 1}\n");
    room.part("p", "s.json", THEME, "\"dark\"");
    room.one("p").from = "n/out";
    room
}

#[test]
fn a_whole_file_and_a_piece_of_it_wait_for_each_other_until_one_holds_it() {
    let two = Act::Wait(Why::Two);
    let mut room = whole_and_part();
    assert_eq!(room.round(), [two, two]);
    assert!(!room.there("s.json"));

    room.one("w").paused = true;
    assert_eq!(room.round()[1], Act::Write, "a paused one blocks nobody");
    let put = room.read("s.json");
    room.one("w").paused = false;
    assert_eq!(room.round(), [two, Act::Rest]);
    assert_eq!(room.read("s.json"), put);

    let mut room = whole_and_part();
    room.one("p").paused = true;
    assert_eq!(room.round()[0], Act::Write);
    room.one("p").paused = false;
    assert_eq!(room.round(), [Act::Rest, two]);
    assert_eq!(room.read("s.json"), "{\"whole\": 1}\n");
}

#[test]
fn a_document_that_now_goes_whole_to_the_file_of_its_piece_writes_nothing_over() {
    let mut room = room();
    room.file("s.json", SETTINGS);
    room.part("a", "s.json", THEME, "\"dark\"");
    room.round();
    let put = room.read("s.json");
    room.one("a").part = None;
    assert_eq!(room.round(), [Act::Wait(Why::Stranger)]);
    assert_eq!(room.read("s.json"), put);
}

#[test]
fn a_piece_that_moves_is_put_anew_and_only_the_old_one_is_taken() {
    for (part, words) in [(THEME, "\"dark\""), (LIST, "\"ours\"")] {
        for other_file in [false, true] {
            let mut room = room();
            room.file("s.json", SETTINGS);
            room.file("t.json", "{\n  \"x\": 1\n}\n");
            room.part("a", "s.json", part, words);
            room.round();
            let file = if other_file { "t.json" } else { "s.json" };
            let next = if part == LIST { "other" } else { "color" };
            let was = room.read(file);
            room.one("a").file = file.to_owned();
            room.one("a").part = Some(piece((part.0, next)));
            assert_eq!(room.round(), [Act::Write, Act::Leave], "{part:?}");
            if other_file {
                assert_eq!(room.read("s.json"), SETTINGS);
                assert!(keeps(&was, &room.read("t.json")));
            }
            assert_eq!(room.taken("a"), [Ok(true)]);
            assert_eq!(room.read("s.json"), SETTINGS, "{part:?} {other_file}");
        }
    }
}

#[test]
fn an_edited_piece_stays_behind_when_its_document_moves() {
    for (part, words) in [(THEME, "\"dark\""), (LIST, "\"ours\"")] {
        let mut room = room();
        room.file("s.json", SETTINGS);
        room.part("a", "s.json", part, words);
        room.round();
        let edited = room.read("s.json").replace(words, "\"theirs\"");
        room.file("s.json", &edited);
        room.one("a").part = Some(piece((part.0, "color")));
        assert_eq!(room.round(), [Act::Write, Act::Wait(Why::Behind)]);
        assert!(keeps(&edited, &room.read("s.json")));
    }
}

#[test]
fn a_lone_file_of_three_pieces_thrown_away_counts_as_one() {
    let mut room = room();
    for (doc, part, words) in &FOUR[..3] {
        room.part(doc, "s.json", *part, words);
    }
    room.round();
    std::fs::remove_file(room.root.join("s.json")).unwrap();
    assert_eq!(room.round(), [Act::Wait(Why::Gone); 3]);
    assert!(!room.there("s.json"));
}

#[test]
fn what_connects_an_agent_is_never_put_and_what_the_person_has_of_it_stops_nothing() {
    let start = "{\n  \"mcpServers\": {\n    \"x\": {\"command\": \"y\"}\n  }\n}\n";
    let mut room = room();
    room.file("s.json", start);
    room.part("a", "s.json", THEME, "{\"mcpServers\": {}}");
    room.part("b", "s.json", (Kind::Key, "mcpServers.z"), "1");
    assert_eq!(room.round(), [Act::Wait(Why::Connects); 2]);
    assert_eq!(room.read("s.json"), start);
    room.says("a", "\"dark\"");
    room.all.truncate(1);
    assert_eq!(room.round(), [Act::Write]);
    assert_eq!(room.taken("a"), [Ok(true)]);
    assert_eq!(room.read("s.json"), start);
}

#[test]
fn a_piece_that_has_a_program_run_something_waits_alone_or_made_of_several() {
    let mut alone = room();
    alone.file("n.md", NOTES);
    alone.part("a", "n.md", (Kind::Line, "Now:"), "Now: !`whoami`");
    assert_eq!(alone.round(), [Act::Wait(Why::Runs)]);
    assert_eq!(alone.read("n.md"), NOTES);
    alone.says("a", "Now: `whoami`");
    assert_eq!(alone.round(), [Act::Write]);

    let theirs = "Now: !`date`\n";
    let mut beside = room();
    beside.file("n.md", theirs);
    beside.part("a", "n.md", RULE, "export A=1");
    assert_eq!(beside.round(), [Act::Write], "the person has it there");

    for (last, why) in [
        ("\"hooks\": {} }", Why::Runs),
        ("\"mcpServers\": {} }", Why::Connects),
    ] {
        let mut several = room();
        several.file("n.md", "");
        several.part("a", "n.md", (Kind::Line, "{"), "{");
        several.part("b", "n.md", (Kind::Line, "\""), last);
        assert_eq!(several.round(), [Act::Write, Act::Wait(why)], "{last}");
        assert_eq!(several.read("n.md"), "{\n");
    }
    for fence in ["---", "+++"] {
        let mut header = room();
        header.file("n.md", "");
        header.part("a", "n.md", (Kind::Line, fence), fence);
        assert_eq!(header.round(), [Act::Wait(Why::Unfit)], "{fence}");
        assert_eq!(header.read("n.md"), "");
    }
}

#[test]
fn a_file_of_several_pieces_comes_from_all_their_documents() {
    let from = |room: &Room| linked::said_from(&room.home, &room.root.join("n.md"));
    let of = |docs: &[&str]| Some(Some(docs.iter().map(|one| (*one).to_owned()).collect()));
    let mut room = room();
    room.file("n.md", NOTES);
    room.part("a", "n.md", RULE, "export A=1");
    room.round();
    assert_eq!(from(&room), of(&["the a"]));
    room.part("b", "n.md", (Kind::Line, "export B"), "export B=1");
    room.round();
    assert_eq!(from(&room), of(&["the a", "the b"]));
    assert_eq!(room.taken("b"), [Ok(true)]);
    assert_eq!(
        from(&room),
        of(&["the a", "the b"]),
        "a word of it may stay"
    );
}

#[test]
fn what_the_person_has_that_runs_lets_nothing_else_run_or_connect() {
    const QUOTE: (Kind, &str) = (Kind::Line, "\"");
    let hooks = "\"hooks\": {} }";
    let servers = "\"mcpServers\": {} }";
    for (theirs, line, why) in [
        ("{\nNow: !`date`\n", servers, Why::Connects),
        ("{\nNow: !`date`\n", hooks, Why::Runs),
        (
            "{ \"mcpServers\": { \"mine\": {} },\n",
            servers,
            Why::Connects,
        ),
        ("Now: !`date`\n", "\" !`whoami`", Why::Runs),
        ("Now: !`date`\n```!\ndate\n", "\" whoami", Why::Runs),
    ] {
        let mut room = room();
        room.file("n.md", theirs);
        room.part("a", "n.md", QUOTE, line);
        assert_eq!(room.round(), [Act::Wait(why)], "{theirs:?} {line}");
        assert_eq!(room.read("n.md"), theirs);
        room.agrees("a");
        if why == Why::Connects {
            assert_eq!(
                room.round(),
                [Act::Wait(why)],
                "no yes opens it: {theirs:?}"
            );
            assert_eq!(room.read("n.md"), theirs);
            continue;
        }
        assert_eq!(room.round(), [Act::Write], "{theirs:?} {line}");
        assert_eq!(room.round(), [Act::Rest]);
        assert_eq!(room.taken("a"), [Ok(true)]);
        assert_eq!(room.read("n.md"), theirs);
        room.says("a", &format!("{line} again"));
        assert_eq!(
            room.round(),
            [Act::Wait(why)],
            "put again, it is asked again"
        );
    }
}

#[test]
fn what_the_person_has_that_runs_and_stays_as_it_was_stops_no_piece() {
    for theirs in [
        "---\nhooks: x\n---\nWords.\n",
        "Now: !`date`\n\n```!\ndate\n```\n",
        "---\nmcpServers: x\n---\nNow: !`date`\n",
        "{{< toc >}}\n# My MCP hooks\n",
    ] {
        let mut room = room();
        room.file("n.md", theirs);
        room.part("a", "n.md", RULE, "export A=1");
        assert_eq!(room.round(), [Act::Write], "{theirs:?}");
        room.says("a", "export A=2");
        assert_eq!(room.round(), [Act::Write], "{theirs:?}");
        assert_eq!(room.taken("a"), [Ok(true)]);
        assert_eq!(room.read("n.md"), theirs);
        assert_eq!(room.round(), [Act::Write], "put again: {theirs:?}");
    }
}

#[test]
fn a_piece_is_taken_from_a_file_somebody_made_connect_or_run_since() {
    for last in ["\"mcpServers\": {} }\n", "\"hooks\": {} }\n"] {
        let mut room = room();
        room.file("n.md", "{\n");
        room.part("a", "n.md", RULE, "export A=1");
        assert_eq!(room.round(), [Act::Write]);
        room.file("n.md", &format!("{{\nexport A=1\n{last}"));
        assert_eq!(room.taken("a"), [Ok(true)], "{last}");
        assert_eq!(room.read("n.md"), format!("{{\n{last}"));
    }
}

#[test]
fn a_yes_to_words_that_nothing_ran_does_not_have_them_run() {
    let mut room = room();
    room.file("n.md", "mine\n");
    room.part("a", "n.md", (Kind::Line, "{"), "{ \"hooks\": {} }");
    room.agrees("a");
    room.file("n.md", "");
    assert_eq!(room.round(), [Act::Wait(Why::Runs)]);
    assert_eq!(room.read("n.md"), "");
    room.agrees("a");
    assert_eq!(room.round(), [Act::Write]);
}

#[test]
fn a_yes_names_each_line_that_would_run_for_it_whoever_wrote_it() {
    let mut room = room();
    room.file("n.md", "mine\n");
    room.part("a", "n.md", (Kind::Line, "Now:"), "Now: one");
    assert_eq!(room.round(), [Act::Write]);
    room.file("n.md", "mine\nNow: one\ndate\n");
    room.says("a", "Now: ```!");
    assert_eq!(room.round(), [Act::Wait(Why::Runs)]);
    room.agrees("a");
    let since = "mine\nNow: one\nwhoami\n";
    room.file("n.md", since);
    assert_eq!(room.round(), [Act::Wait(Why::Runs)], "nobody saw that line");
    assert_eq!(room.read("n.md"), since);
    room.agrees("a");
    assert_eq!(room.round(), [Act::Write]);
    assert_eq!(room.read("n.md"), "mine\nNow: ```!\nwhoami\n");
}

#[test]
fn a_change_elsewhere_in_the_file_that_runs_nothing_more_keeps_the_yes() {
    let mut room = room();
    room.file("n.md", "Mine: !`date`\n");
    room.part("a", "n.md", (Kind::Line, "Now:"), "Now: !`whoami`");
    assert_eq!(room.round(), [Act::Wait(Why::Runs)]);
    room.agrees("a");
    room.file("n.md", "Mine: !`date`\nMore words.\n");
    assert_eq!(room.round(), [Act::Write]);
}

#[test]
fn a_yes_over_what_somebody_edited_says_too_that_it_would_run() {
    let mut room = room();
    room.file("n.md", "mine\n");
    room.part("a", "n.md", (Kind::Line, "Now:"), "Now: one");
    assert_eq!(room.round(), [Act::Write]);
    room.file("n.md", "mine\nNow: two\n");
    room.answer("a", Some("Now: two"));
    room.says("a", "Now: !`whoami`");
    room.answer("a", Some("Now: two"));
    assert!(
        matches!(room.round()[..], [Act::Wait(_)]),
        "said as plain words"
    );
    assert_eq!(room.read("n.md"), "mine\nNow: two\n");
    room.agrees("a");
    assert_eq!(room.round(), [Act::Write]);
    assert_eq!(room.read("n.md"), "mine\nNow: !`whoami`\n");
}

#[test]
fn all_the_pieces_go_with_their_mirror_though_one_hides_a_header() {
    let mut room = room();
    room.part("a", "n.md", RULE, "export A=1");
    room.part("b", "n.md", (Kind::Line, "{"), "{ \"hooks\": {} }");
    assert_eq!(room.round(), [Act::Write; 2]);
    let told = stopped(&room, None);
    assert!(told.iter().all(|one| one.act == Act::Leave), "{told:?}");
    assert!(!room.there("n.md"));
}

#[test]
fn a_piece_that_hides_a_header_by_being_over_it_is_not_taken_away() {
    let mut room = room();
    room.file("n.md", "");
    room.part("a", "n.md", RULE, "export A=1");
    room.part("b", "n.md", (Kind::Line, "{"), "{ \"hooks\": {} }");
    assert_eq!(
        room.round(),
        [Act::Write; 2],
        "only words, under another line"
    );
    assert_eq!(room.taken("a"), [Err(Why::Runs)]);
    assert_eq!(room.read("n.md"), "export A=1\n{ \"hooks\": {} }\n");
}

#[test]
fn a_file_that_cannot_be_read_for_what_it_is_waits_untouched() {
    for bytes in [&b"{\"a\": \"\xff\"}"[..], b"{\"a\": ", b"[1, 2]"] {
        let mut room = room();
        std::fs::write(room.root.join("s.json"), bytes).unwrap();
        room.part("a", "s.json", THEME, "\"dark\"");
        assert_eq!(room.round(), [Act::Wait(Why::Unfit)], "{bytes:?}");
        assert_eq!(std::fs::read(room.root.join("s.json")).unwrap(), bytes);
    }
}

#[test]
fn a_piece_is_never_put_through_a_link() {
    let mut room = room();
    let outside = room.home.with_file_name("elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("s.json"), SETTINGS).unwrap();
    linked_folder(&room.root.join("in"), &outside);
    room.part("a", "in/s.json", THEME, "\"dark\"");
    assert_eq!(room.round(), [Act::Wait(Why::Linked)]);
    assert_eq!(
        std::fs::read_to_string(outside.join("s.json")).unwrap(),
        SETTINGS
    );
}

#[test]
fn a_piece_said_again_after_ours_waits_as_repeated() {
    for (file, start, part, words, again) in [
        (
            "s.json",
            "{\n  \"x\": 1\n}\n",
            THEME,
            "\"dark\"",
            ",\n  \"theme\": \"two\"\n}",
        ),
        ("n.md", NOTES, RULE, "export A=1", "export A=2\n"),
    ] {
        let mut room = room();
        room.file(file, start);
        room.part("a", file, part, words);
        room.round();
        let now = room.read(file);
        let now = match file {
            "s.json" => now.replace("\n}", again),
            _ => format!("{now}{again}"),
        };
        room.file(file, &now);
        assert_eq!(room.round(), [Act::Wait(Why::Repeated)], "{now:?}");
        assert_eq!(room.read(file), now);
    }
}

#[test]
fn a_file_that_changes_while_it_is_being_written_keeps_the_change() {
    let mut room = room();
    room.file("s.json", SETTINGS);
    room.part("a", "s.json", THEME, "\"dark\"");
    let at = room.root.join("s.json");
    let theirs = SETTINGS.replace("12", "14");
    let told = room.round_while(|| std::fs::write(&at, &theirs).unwrap());
    assert_eq!(told, [Act::Wait(Why::Moving)]);
    assert_eq!(room.read("s.json"), theirs);
    assert_eq!(room.round(), [Act::Write]);
    assert!(keeps(&theirs, &room.read("s.json")) && room.nothing_begun());
}

#[test]
fn a_piece_is_never_read_back_into_its_document() {
    let mut room = room();
    room.ways.back = true;
    room.file("s.json", SETTINGS);
    room.part("a", "s.json", THEME, "\"dark\"");
    room.round();
    let edited = room.read("s.json").replace("\"dark\"", "\"theirs\"");
    room.file("s.json", &edited);
    assert!(matches!(room.round()[..], [Act::Wait(_)]));
    assert_eq!(room.read("s.json"), edited);
    assert_eq!(room.one("a").words, "\"dark\"");
}

struct Dice(u64);

impl Dice {
    fn under(&mut self, many: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % many
    }
}

const PLAYERS: [(&str, (Kind, &str)); 3] = [
    ("key", THEME),
    ("deep", (Kind::Key, "tool.name")),
    ("item", LIST),
];

fn bare(mut all: Value) -> Value {
    if let Value::Object(map) = &mut all {
        for value in map.values_mut() {
            *value = bare(value.take());
        }
        map.retain(|_, value| {
            !value.is_null()
                && value.as_object().is_none_or(|one| !one.is_empty())
                && value.as_array().is_none_or(|one| !one.is_empty())
        });
    }
    all
}

fn without_ours(mut all: Value, ours: &[Option<String>; 3]) -> Value {
    if let Some(said) = &ours[0] {
        assert_eq!(all["theme"].take(), json!(said));
    }
    if let Some(said) = &ours[1] {
        assert_eq!(all["tool"]["name"].take(), json!(said));
    }
    if let Some(said) = &ours[2] {
        let list = all["list"].as_array_mut().unwrap();
        let nth = list.iter().position(|one| *one == json!(said)).unwrap();
        list.remove(nth);
    }
    bare(all)
}

fn person_edits_a_piece(
    now: &mut Value,
    model: &mut Value,
    ours: &mut Option<String>,
    nth: usize,
    mine: &str,
) {
    let Some(said) = ours.take() else {
        return;
    };
    match nth {
        0 => {
            now["theme"] = json!(mine);
            model["theme"] = json!(mine);
        }
        1 => {
            now["tool"]["name"] = json!(mine);
            model["tool"]["name"] = json!(mine);
        }
        _ => {
            let list = now["list"].as_array_mut().unwrap();
            let at = list.iter().position(|one| *one == json!(said)).unwrap();
            list[at] = json!(mine);
            model["list"].as_array_mut().unwrap().push(json!(mine));
        }
    }
}

fn sorted(mut all: Value) -> Value {
    if let Some(list) = all.get_mut("list").and_then(Value::as_array_mut) {
        list.sort_by_key(ToString::to_string);
    }
    all
}

fn written(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap() + "\n"
}

#[test]
fn whatever_happens_in_turn_what_tisty_did_not_put_stays_as_the_person_has_it() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    let mut model = json!({ "size": 1, "list": ["mine"] });
    let mut room = room();
    room.file("s.json", &written(&model));
    for (doc, part) in PLAYERS {
        room.part(doc, "s.json", part, &format!("\"{doc}0\""));
    }
    let mut ours: [Option<String>; 3] = [None, None, None];
    for step in 0..60 {
        let nth = usize::try_from(dice.under(3)).unwrap();
        let doc = PLAYERS[nth].0;
        let what = dice.under(5);
        match what {
            0 => room.says(doc, &format!("\"{doc}{step}\"")),
            1 => {
                let mut now: Value = serde_json::from_str(&room.read("s.json")).unwrap();
                let key = format!("mine{}", dice.under(4));
                now[&key] = json!(step);
                model[&key] = json!(step);
                room.file("s.json", &written(&now));
            }
            2 => {
                let mut now: Value = serde_json::from_str(&room.read("s.json")).unwrap();
                let mine = format!("person{step}");
                person_edits_a_piece(&mut now, &mut model, &mut ours[nth], nth, &mine);
                room.file("s.json", &written(&now));
            }
            3 => {
                for (nth, act) in room.round().into_iter().enumerate() {
                    if act == Act::Write {
                        ours[nth] = Some(room.all[nth].words.trim_matches('"').to_owned());
                    }
                }
            }
            _ => {
                if room.taken(doc) == [Ok(true)] {
                    ours[nth] = None;
                }
            }
        }
        let now: Value = serde_json::from_str(&room.read("s.json")).unwrap();
        assert_eq!(
            sorted(without_ours(now, &ours)),
            sorted(bare(model.clone())),
            "step {step}, did {what} to {doc}"
        );
    }
}

fn stopped(room: &Room, doc: Option<&str>) -> Vec<Stood> {
    let what = Pause {
        mirror: "m".to_owned(),
        doc: doc.map(str::to_owned),
        place: None,
    };
    let roots = BTreeMap::from([("m/out".to_owned(), room.root.clone())]);
    let known = room.open();
    let ahead = foresee_let_go(
        &room.home,
        &known,
        std::slice::from_ref(&what),
        &roots,
        &|_| Ok(()),
    );
    let as_seen = |told: &[Stood]| told == ahead;
    let parts = [(what, false)];
    let told = let_go_agreed(&room.home, HERE, &parts, &roots, &|_| Ok(()), &as_seen);
    let told = told.expect("nothing changed since it was shown");
    assert_eq!(ahead, told, "what is shown before is what goes");
    told
}

#[test]
fn letting_a_document_go_takes_its_piece_from_a_file_of_the_person_and_says_which() {
    let mut room = room();
    room.file("s.json", SETTINGS);
    room.part("a", "s.json", THEME, "\"dark\"");
    room.round();
    let told = stopped(&room, Some("a"));
    assert_eq!(told.len(), 1);
    assert_eq!(
        (told[0].act, &told[0].part),
        (Act::Leave, &Some(piece(THEME)))
    );
    assert_eq!(room.read("s.json"), SETTINGS);
}

#[test]
fn two_pieces_let_go_at_once_leave_no_file_that_tisty_made() {
    let pair = [("v", (Kind::Key, "version"), "1"), ("i", LIST, "\"ours\"")];
    let mut wrong = Vec::new();
    for order in [[0, 1], [1, 0]] {
        let mut room = room();
        for nth in order {
            let (doc, part, words) = pair[nth];
            room.part(doc, "s.json", part, words);
            room.round();
        }
        let told = stopped(&room, None);
        assert!(told.iter().all(|one| one.act == Act::Leave), "{told:?}");
        assert_eq!(told.len(), 2);
        if room.there("s.json") {
            wrong.push(format!("{order:?} {:?}", room.read("s.json")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_piece_somebody_changed_stays_when_its_document_is_let_go() {
    for (part, words) in [(THEME, "\"dark\""), (LIST, "\"ours\"")] {
        let mut room = room();
        room.file("s.json", SETTINGS);
        room.part("a", "s.json", part, words);
        room.round();
        let edited = room.read("s.json").replace(words, "\"theirs\"");
        room.file("s.json", &edited);
        let told = stopped(&room, Some("a"));
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].act, Act::Wait(Why::Behind));
        assert_eq!(told[0].part, Some(piece(part)));
        assert_eq!(room.read("s.json"), edited);
    }
}

#[test]
fn a_piece_written_right_before_a_cut_is_taken_when_its_document_is_let_go() {
    let Cut {
        room, row, after, ..
    } = cut();
    room.begin(&row, Some(row.clone()), SETTINGS, &after);
    let told = stopped(&room, Some("a"));
    assert_eq!(room.read("s.json"), SETTINGS, "{told:?}");
}

fn read_as_meant(text: &str) -> Option<Value> {
    let plain: Vec<&str> = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(|line| line.split("//").next().unwrap_or_default())
        .collect();
    serde_json::from_str(&plain.join("\n")).ok()
}

fn meant(text: &str) -> Value {
    read_as_meant(text).unwrap_or_else(|| panic!("not JSON: {text:?}"))
}

struct Person {
    model: Value,
    notes: Vec<String>,
    made: usize,
}

impl Person {
    fn of(start: &str) -> Self {
        Self {
            model: meant(start),
            notes: Vec::new(),
            made: 0,
        }
    }

    fn writes(&mut self, room: &Room) {
        self.made += 1;
        let (nth, text) = (self.made, room.read("s.json"));
        let now = if nth % 2 == 0 {
            let note = format!("// note {nth}");
            let end = text.rfind('}').unwrap();
            let now = format!("{}{note}\n{}", &text[..end], &text[end..]);
            self.notes.push(note);
            now
        } else {
            let key = format!("mine{nth}");
            self.model[&key] = json!(nth);
            let comma = if meant(&text) == json!({}) { "" } else { "," };
            text.replacen('{', &format!("{{\n  \"{key}\": {nth}{comma}"), 1)
        };
        room.file("s.json", &now);
    }

    fn keeps_all(&self, text: &str) {
        assert_eq!(meant(text), self.model, "{text:?}");
        for note in &self.notes {
            assert!(text.contains(note), "{note} {text:?}");
        }
    }
}

#[test]
fn what_the_person_writes_between_our_writes_stays_after_every_piece_is_taken() {
    let listless = "{\n  \"size\": 12\n}\n";
    for start in [SETTINGS, listless] {
        for moments in [1_u8, 2, 4, 7] {
            for order in orders(&["v", "i", "n", "k"]).into_iter().step_by(5) {
                let mut room = room();
                room.file("s.json", start);
                let mut person = Person::of(start);
                for (nth, (doc, part, words)) in FOUR.into_iter().enumerate() {
                    if nth == 1 && moments & 1 != 0 {
                        person.writes(&room);
                    }
                    room.part(doc, "s.json", part, words);
                    room.round();
                }
                room.says("v", "2");
                room.round();
                if moments & 2 != 0 {
                    person.writes(&room);
                }
                for (nth, doc) in order.iter().enumerate() {
                    if nth == 2 && moments & 4 != 0 {
                        person.writes(&room);
                    }
                    assert_eq!(room.taken(doc), [Ok(true)], "{order:?} {moments}");
                }
                let now = room.read("s.json");
                assert_ne!(now, start, "{order:?} {moments}");
                person.keeps_all(&now);
            }
        }
    }
}

#[test]
fn a_file_put_back_just_as_we_left_it_still_returns_to_its_first_bytes() {
    for start in [SETTINGS, "{}\n"] {
        let mut room = room();
        room.file("s.json", start);
        for (doc, part, words) in FOUR {
            room.part(doc, "s.json", part, words);
        }
        room.round();
        let left = room.read("s.json");
        room.file("s.json", "{\"all\": \"else\"}");
        room.file("s.json", &left);
        for (doc, _, _) in FOUR {
            assert_eq!(room.taken(doc), [Ok(true)]);
        }
        assert_eq!(room.read("s.json"), start);
    }
}

#[test]
fn a_file_tisty_made_stays_for_what_the_person_added_and_goes_when_nothing_is_said() {
    let added = |text: &str, more: &str| text.replacen('{', &format!("{{{more}"), 1);
    for (more, stays) in [
        ("\n  // mine\n", true),
        ("\n  \"mine\": 1,", true),
        ("   ", false),
    ] {
        let mut room = room();
        room.part("v", "s.json", (Kind::Key, "version"), "1");
        room.part("i", "s.json", LIST, "\"ours\"");
        room.round();
        let now = added(&room.read("s.json"), more);
        room.file("s.json", &now);
        for doc in ["v", "i"] {
            assert_eq!(room.taken(doc), [Ok(true)], "{more:?}");
        }
        assert_eq!(room.there("s.json"), stays, "{more:?}");
        if stays {
            let left = room.read("s.json");
            assert!(left.contains("mine"), "{left:?}");
            assert!(
                !left.contains("version") && !left.contains("list"),
                "{left:?}"
            );
        }
    }
}

#[test]
fn the_second_document_to_say_an_item_takes_it_over_when_the_first_is_let_go() {
    for start in [None, Some(SETTINGS)] {
        for words in ["\"same\"", "{\n  \"a\": 1\n}"] {
            let mut room = room();
            if let Some(start) = start {
                room.file("s.json", start);
            }
            room.part("a", "s.json", LIST, words);
            room.part("b", "s.json", LIST, words);
            assert_eq!(room.round(), [Act::Write, Act::Note]);
            let put = room.read("s.json");
            assert_eq!(room.made("b"), None);
            assert_eq!(stopped(&room, Some("a")), []);
            assert_eq!(room.row("a"), None);
            assert!(room.made("b").is_some());
            assert_eq!(room.read("s.json"), put);
            assert_eq!(stopped(&room, Some("b"))[0].act, Act::Leave);
            assert_eq!(
                room.there("s.json").then(|| room.read("s.json")).as_deref(),
                start
            );
        }
    }
}

fn two_files() -> Room {
    let mut room = room();
    room.file("s.json", SETTINGS);
    room.file("t.json", SETTINGS);
    room.part("a", "s.json", THEME, "\"dark\"");
    room.part("b", "t.json", THEME, "\"dark\"");
    room.round();
    room
}

#[test]
fn a_folder_that_lost_all_its_files_is_written_only_with_a_yes_to_those_very_words() {
    let room = two_files();
    std::fs::remove_file(room.root.join("s.json")).unwrap();
    std::fs::remove_file(room.root.join("t.json")).unwrap();
    assert_eq!(room.round(), [Act::Wait(Why::NoPlace); 2]);
    let at = room.root.join("s.json");
    let yes = |words: &str| Answer {
        keep: Side::Doc,
        here: printed(words.as_bytes()),
        there: None,
        anew: true,
    };
    let key = piece(THEME);
    room.change(|book| book.answer(Spot::of(&at, Some(&key), "a"), yes("\"other\"")));
    assert_eq!(room.round(), [Act::Wait(Why::NoPlace); 2]);
    assert!(!room.there("s.json"));
    room.change(|book| book.answer(Spot::of(&at, Some(&key), "a"), yes("\"dark\"")));
    assert_eq!(room.round(), [Act::Write, Act::Wait(Why::NoPlace)]);
    assert!(room.read("s.json").contains("\"theme\": \"dark\""));
}

#[test]
fn a_disk_that_goes_between_the_read_and_the_write_gets_nothing_new() {
    let mut room = two_files();
    room.part("c", "u.json", THEME, "\"dark\"");
    let root = room.root.clone();
    let told = room.round_while(|| {
        std::fs::remove_file(root.join("s.json")).unwrap();
        std::fs::remove_file(root.join("t.json")).unwrap();
    });
    assert_eq!(told[2], Act::Wait(Why::NoPlace), "{told:?}");
    assert!(!room.there("u.json"));
}

#[test]
fn a_folder_that_goes_before_its_first_piece_is_not_made_again() {
    let mut room = room();
    room.part("a", "s.json", THEME, "\"dark\"");
    let root = room.root.clone();
    let told = room.round_while(|| std::fs::remove_dir(&root).unwrap());
    assert_eq!(told, [Act::Wait(Why::NoPlace)]);
    assert!(!room.root.exists(), "{told:?}");
}

fn blocked(room: &Room) -> String {
    let held = room.read("s.json");
    std::fs::remove_file(room.root.join("s.json")).unwrap();
    std::fs::create_dir(room.root.join("s.json")).unwrap();
    held
}

fn unblocked(room: &Room, held: &str) {
    std::fs::remove_dir(room.root.join("s.json")).unwrap();
    room.file("s.json", held);
}

#[test]
fn a_cut_over_a_file_that_cannot_be_read_is_kept_until_it_can() {
    let mut room = room();
    room.file("s.json", SETTINGS);
    room.part("a", "s.json", THEME, "\"dark\"");
    room.round();
    let (before, was) = (room.book_json(), room.read("s.json"));
    room.says("a", "\"light\"");
    room.round();
    let (row, after) = (room.row("a").unwrap(), room.read("s.json"));
    room.restore_book(before.as_deref());
    room.begin(&row, Some(row.clone()), &was, &after);
    let held = blocked(&room);
    let told = stopped(&room, Some("a"));
    assert_eq!(told[0].act, Act::Wait(Why::Moving), "{told:?}");
    assert!(matches!(room.round()[..], [Act::Wait(_)]));
    assert!(!room.nothing_begun());
    unblocked(&room, &held);
    assert_eq!(room.round(), [Act::Rest]);
    assert!(room.made("a").is_some() && room.nothing_begun());
}

#[test]
fn letting_go_over_a_first_put_that_cannot_be_read_yet_is_told() {
    let Cut {
        room, row, after, ..
    } = cut();
    room.begin(&row, Some(row.clone()), SETTINGS, &after);
    let held = blocked(&room);
    let told = stopped(&room, Some("a"));
    unblocked(&room, &held);
    assert!(
        !told.is_empty(),
        "nothing said of a piece that is still there"
    );
}

fn texts(room: &Room) -> usize {
    std::fs::read_dir(room.home.join("texts")).map_or(0, Iterator::count)
}

#[test]
fn how_a_file_was_is_kept_while_a_piece_of_ours_is_in_it_and_no_longer() {
    let mut room = room();
    room.file("s.json", SETTINGS);
    room.part("a", "s.json", THEME, "\"dark\"");
    room.part("b", "s.json", LIST, "\"ours\"");
    room.round();
    assert_eq!(texts(&room), 1);
    room.says("a", "\"light\"");
    room.round();
    room.open().keep(&room.home).unwrap();
    assert_eq!(texts(&room), 1);
    room.taken("a");
    assert_eq!(texts(&room), 1);
    room.taken("b");
    assert_eq!(
        (texts(&room), room.read("s.json")),
        (0, SETTINGS.to_owned())
    );
}

impl Room {
    /// Does one write of the piece of `doc`, then leaves the book as a cut before `ended` would.
    fn cut_after(&mut self, doc: &str, does: impl FnOnce(&mut Self)) -> bool {
        self.cut(doc, true, does)
    }

    /// Cut with the book told and the file not written yet.
    fn cut_before(&mut self, doc: &str, does: impl FnOnce(&mut Self)) -> bool {
        self.cut(doc, false, does)
    }

    fn cut(&mut self, doc: &str, landed: bool, does: impl FnOnce(&mut Self)) -> bool {
        self.open().taken_up(&self.home);
        let before = self.book_json();
        let was = self.there("s.json").then(|| self.read("s.json"));
        let old = self.row(doc);
        does(self);
        let after = self.there("s.json").then(|| self.read("s.json"));
        if was == after {
            return false;
        }
        let new = self.row(doc);
        let row = new.clone().or(old).unwrap();
        let done = self.open();
        let one = Begun {
            at: row.at.clone(),
            key: row.spot().key(),
            also: Vec::new(),
            row: new,
            file: after.map(|text| printed(text.as_bytes())),
            bare: done.bare(&row.at).cloned(),
        };
        self.restore_book(before.as_deref());
        let wrote = was.clone();
        let was = was.unwrap_or_default();
        let mut book = self.open();
        book.taken_up(&self.home);
        book.begin(&self.home, one, &was).unwrap();
        if !landed {
            match wrote {
                Some(was) => self.file("s.json", &was),
                None => std::fs::remove_file(self.root.join("s.json")).unwrap(),
            }
        }
        true
    }
}

#[test]
fn two_cuts_in_a_row_forget_no_piece() {
    let mut room = room();
    room.file("s.json", SETTINGS);
    for (doc, part, words) in &FOUR[..2] {
        room.part(doc, "s.json", *part, words);
        assert!(room.cut_after(doc, |room| drop(room.round())));
    }
    room.round();
    for doc in ["v", "i"] {
        assert!(room.made(doc).is_some(), "{doc}: {:?}", room.row(doc));
    }
}

const MANY: [(&str, (Kind, &str)); 6] = [
    ("theme", THEME),
    ("name", (Kind::Key, "tool.name")),
    ("kind", (Kind::Key, "tool.kind")),
    ("item", LIST),
    ("one", LIST),
    ("two", LIST),
];

fn words_of(doc: &str, step: usize) -> String {
    match doc {
        "one" | "two" => "\"same\"".to_owned(),
        _ => format!("\"{doc}{step}\""),
    }
}

fn is_ours(value: &Value) -> bool {
    value.as_str().is_some_and(|said| {
        said == "same"
            || ["theme", "name", "kind", "item"].iter().any(|doc| {
                let rest = said.strip_prefix(doc);
                rest.is_some_and(|one| one.bytes().all(|one| one.is_ascii_digit()))
            })
    })
}

/// Takes what reads as Tisty's out of `all`, and says what that was.
fn pluck(all: &mut Value) -> Vec<String> {
    let mut ours = Vec::new();
    for path in ["/theme", "/tool/name", "/tool/kind"] {
        if let Some(value) = all.pointer_mut(path).filter(|one| is_ours(one)) {
            ours.push(value.take().to_string());
        }
    }
    if let Some(list) = all.get_mut("list").and_then(Value::as_array_mut) {
        list.retain(|one| {
            let mine = is_ours(one);
            if mine {
                ours.push(one.to_string());
            }
            !mine
        });
    }
    ours
}

impl Room {
    /// What Tisty would know it put, once it looked again. The book on the disk is left as it is.
    fn known(&self) -> Vec<String> {
        let Some(said) = self.book_json() else {
            return Vec::new();
        };
        let aside = tempfile::tempdir().unwrap();
        std::fs::write(aside.path().join("book.json"), said).unwrap();
        let mut book = Book::open(aside.path(), HERE).unwrap();
        book.taken_up(aside.path());
        book.rows()
            .chain(book.untold())
            .filter_map(|row| row.part.as_ref())
            .filter(|part| part.left.made.is_some())
            .map(|part| part.left.said.clone())
            .collect()
    }

    fn holds(&self, person: &Person) -> Result<(), String> {
        if !self.there("s.json") {
            let nothing = person.notes.is_empty() && bare(person.model.clone()) == json!({});
            return nothing.then_some(()).ok_or("the file is gone".to_owned());
        }
        let text = self.read("s.json");
        if let Some(note) = person.notes.iter().find(|one| !text.contains(*one)) {
            return Err(format!("{note} is lost: {text:?}"));
        }
        let mut all = read_as_meant(&text).ok_or_else(|| format!("broken: {text:?}"))?;
        let ours = pluck(&mut all);
        if sorted(bare(all)) != sorted(bare(person.model.clone())) {
            return Err(format!(
                "not as the person has it: {text:?} vs {}",
                person.model
            ));
        }
        let mut known = self.known();
        for one in ours {
            let Some(nth) = known.iter().position(|said| *said == one) else {
                return Err(format!("nobody knows {one} is ours: {text:?}"));
            };
            known.remove(nth);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
enum Turn {
    Put,
    Change,
    Take,
}

fn turned(room: &mut Room, turn: Turn, doc: &'static str, part: (Kind, &str), step: usize) -> Told {
    match turn {
        Turn::Put => room.part(doc, "s.json", part, &words_of(doc, step)),
        Turn::Change => room.says(doc, &words_of(doc, step)),
        Turn::Take => {
            room.all.retain(|one| one.doc != doc);
            return room.taken(doc);
        }
    }
    room.round();
    Vec::new()
}

type Told = Vec<Result<bool, Why>>;

fn may_stay(doc: &str, told: &Told, edited: &[&str]) -> bool {
    told.iter().all(|one| match one {
        Ok(_) => true,
        Err(why) => *why == Why::Behind && edited.contains(&doc),
    })
}

fn person_takes_over(room: &Room, person: &mut Person, doc: &str, step: usize) -> bool {
    let (path, name) = match doc {
        "theme" => ("/theme", "theme"),
        "name" => ("/tool/name", "name"),
        "kind" => ("/tool/kind", "kind"),
        _ => return false,
    };
    if !room.there("s.json") {
        return false;
    }
    let text = room.read("s.json");
    let all = meant(&text);
    let Some(said) = all.pointer(path).filter(|one| is_ours(one)) else {
        return false;
    };
    let mine = format!("person{step}");
    room.file(
        "s.json",
        &text.replacen(&said.to_string(), &format!("\"{mine}\""), 1),
    );
    match name {
        "theme" => person.model["theme"] = json!(mine),
        _ => person.model["tool"][name] = json!(mine),
    }
    true
}

fn played(
    seed: u64,
    start: Option<&str>,
    edits: bool,
    log: &mut Vec<String>,
) -> Result<(), String> {
    let mut dice = Dice(seed);
    let mut room = room();
    if let Some(start) = start {
        room.file("s.json", start);
    }
    let mut person = Person::of(start.unwrap_or("{}"));
    let mut edited = Vec::new();
    for step in 0..STEPS {
        let (doc, part) = MANY[usize::try_from(dice.under(6)).unwrap()];
        let here = room.all.iter().any(|one| one.doc == doc);
        match dice.under(10) {
            0 => {
                log.push(format!("{step} backup"));
                room.change(Book::forget_bases);
            }
            1 | 2 if edits && room.there("s.json") => {
                log.push(format!("{step} person writes elsewhere"));
                person.writes(&room);
            }
            3 if edits && dice.under(3) == 0 => {
                if person_takes_over(&room, &mut person, doc, step) {
                    log.push(format!("{step} person takes over {doc}"));
                    edited.push(doc);
                }
            }
            roll => {
                let turn = match (here, roll) {
                    (false, _) => Turn::Put,
                    (true, 4..=6) => Turn::Take,
                    (true, _) => Turn::Change,
                };
                let cut = dice.under(5);
                log.push(format!("{step} {turn:?} {doc} cut={cut}"));
                // Whatever was still to be written goes first, so that the cut is of one write.
                if !matches!(turn, Turn::Take) {
                    room.round();
                }
                let mut told = Vec::new();
                let mut does = |room: &mut Room| told = turned(room, turn, doc, part, step);
                match cut {
                    0 | 1 => drop(room.cut_after(doc, &mut does)),
                    2 => drop(room.cut_before(doc, &mut does)),
                    _ => does(&mut room),
                }
                if !may_stay(doc, &told, &edited) {
                    return Err(format!("take of {doc}: {told:?}"));
                }
            }
        }
        room.holds(&person)?;
    }
    room.all.clear();
    let mut left: Vec<&str> = MANY.iter().map(|one| one.0).collect();
    while !left.is_empty() {
        let nth = usize::try_from(dice.under(left.len() as u64)).unwrap();
        let doc = left.remove(nth);
        log.push(format!("end take {doc}"));
        let told = room.taken(doc);
        if !may_stay(doc, &told, &edited) {
            return Err(format!("last take of {doc}: {told:?}"));
        }
        room.holds(&person)?;
    }
    let now = room.there("s.json").then(|| room.read("s.json"));
    if person.made == 0 && edited.is_empty() && now.as_deref() != start {
        return Err(format!("not the first bytes: {now:?}"));
    }
    let mut all = now.as_deref().map_or(json!({}), meant);
    let ours = pluck(&mut all);
    match ours.is_empty() {
        true => Ok(()),
        false => Err(format!("left of ours {ours:?}: {now:?}")),
    }
}

const STEPS: usize = 30;
const SEEDS: u64 = 3;

#[test]
fn many_pieces_with_cuts_and_backups_leave_the_file_as_the_person_has_it() {
    let mut wrong = Vec::new();
    for nth in 1..=SEEDS {
        let seed = nth.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        for start in [None, Some(SETTINGS)] {
            for edits in [false, true] {
                let mut log = Vec::new();
                if let Err(why) = played(seed, start, edits, &mut log) {
                    let start = start.is_some();
                    wrong.push((
                        log.len(),
                        format!("nth={nth} start={start} edits={edits}: {why}\n  {log:?}"),
                    ));
                }
            }
        }
    }
    wrong.sort();
    let shortest: Vec<&str> = wrong.iter().take(6).map(|one| one.1.as_str()).collect();
    assert!(
        wrong.is_empty(),
        "{} runs wrong:\n{}",
        wrong.len(),
        shortest.join("\n")
    );
}

#[test]
fn a_cut_piece_stays_ours_though_the_person_writes_elsewhere_before_the_next_round() {
    let mut wrong = Vec::new();
    for changed in [false, true] {
        let mut room = room();
        room.file("s.json", SETTINGS);
        room.part("a", "s.json", THEME, "\"dark\"");
        if changed {
            room.round();
            room.says("a", "\"light\"");
        }
        assert!(room.cut_after("a", |room| drop(room.round())));
        let mut person = Person::of(SETTINGS);
        person.writes(&room);
        let told = room.round();
        let gone = room.taken("a");
        if gone != [Ok(true)] || room.read("s.json").contains("theme") {
            wrong.push(format!("changed={changed}: {told:?} then {gone:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_take_that_was_cut_and_whose_piece_the_person_put_back_is_still_to_be_taken() {
    for elsewhere in [false, true] {
        for (part, words) in [(THEME, "\"dark\""), (LIST, "\"ours\"")] {
            let mut room = room();
            room.file("s.json", SETTINGS);
            room.part("a", "s.json", part, words);
            room.round();
            let put = room.read("s.json");
            assert!(room.cut_after("a", |room| drop(room.taken("a"))));
            room.file("s.json", &put);
            let mut person = Person::of(SETTINGS);
            if elsewhere {
                person.writes(&room);
            }
            assert_eq!(room.taken("a"), [Ok(true)], "{part:?} {elsewhere}");
            match elsewhere {
                true => person.keeps_all(&room.read("s.json")),
                false => assert_eq!(room.read("s.json"), SETTINGS),
            }
        }
    }
}

#[test]
fn a_document_that_changes_an_item_another_one_says_too_leaves_it_to_that_one() {
    let mut room = room();
    room.file("s.json", SETTINGS);
    room.part("a", "s.json", LIST, "\"same\"");
    room.part("b", "s.json", LIST, "\"same\"");
    assert_eq!(room.round(), [Act::Write, Act::Note]);
    room.says("a", "\"other\"");
    assert_eq!(room.round(), [Act::Write, Act::Rest]);
    let now = room.read("s.json");
    assert!(
        now.contains("\"same\"") && now.contains("\"other\""),
        "{now}"
    );
    assert!(room.made("a").is_some() && room.made("b").is_some());
    assert_eq!(room.round(), [Act::Rest, Act::Rest]);
    assert_eq!(
        (room.taken("a"), room.taken("b")),
        (vec![Ok(true)], vec![Ok(true)])
    );
    assert_eq!(room.read("s.json"), SETTINGS);
}

const SECTION: (Kind, &str) = (Kind::Section, "Rules");

#[test]
fn a_section_is_made_in_a_file_of_the_person_and_follows_its_document() {
    for notes in [NOTES.to_owned(), crlf(NOTES)] {
        let mut room = room();
        room.file("n.md", &notes);
        room.part("a", "n.md", SECTION, "be kind");
        assert_eq!(room.round(), [Act::Write]);
        let put = room.read("n.md");
        assert!(put.starts_with(&notes), "{put:?}");
        assert!(put.contains("## Rules") && put.contains("be kind"));
        assert_eq!(room.round(), [Act::Rest]);
        room.says("a", "be brief\nand clear");
        assert_eq!(room.round(), [Act::Write]);
        let next = room.read("n.md");
        assert!(
            next.starts_with(&notes) && next.contains("and clear"),
            "{next:?}"
        );
        assert!(!next.contains("be kind"), "{next:?}");
        assert_eq!(room.taken("a"), [Ok(true)]);
        assert_eq!(room.read("n.md"), notes);
    }
}

#[test]
fn a_section_the_person_edited_waits_and_stays_when_its_document_is_let_go() {
    let mut room = room();
    room.file("n.md", NOTES);
    room.part("a", "n.md", SECTION, "be kind");
    room.round();
    let edited = room.read("n.md").replace("be kind", "be mine");
    room.file("n.md", &edited);
    assert_eq!(room.round(), [Act::Wait(Why::OnlyOut)]);
    room.says("a", "be brief");
    assert_eq!(room.round(), [Act::Wait(Why::Both)]);
    stopped(&room, Some("a"));
    assert_eq!(room.read("n.md"), edited);
}

#[test]
fn letting_a_document_go_takes_its_section_and_leaves_what_the_person_added() {
    let mut room = room();
    room.file("n.md", NOTES);
    room.part("a", "n.md", SECTION, "be kind");
    room.round();
    let more = format!("{}\n## Mine\n\nkeep\n", room.read("n.md"));
    room.file("n.md", &more);
    let told = stopped(&room, Some("a"));
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].act, Act::Leave);
    let left = room.read("n.md");
    assert!(
        left.starts_with(NOTES) && left.ends_with("## Mine\n\nkeep\n"),
        "{left:?}"
    );
    assert!(
        !left.contains("Rules") && !left.contains("be kind"),
        "{left:?}"
    );
}

#[test]
fn words_the_person_had_under_the_heading_stop_the_section_of_a_document() {
    let notes = "## Rules\n\nmine\n";
    let mut room = room();
    room.file("n.md", notes);
    room.part("a", "n.md", SECTION, "ours");
    assert_eq!(room.round(), [Act::Wait(Why::Stranger)]);
    assert_eq!(room.read("n.md"), notes);
}

#[test]
fn a_document_whose_words_open_with_a_code_line_keeps_its_blanks_and_rests() {
    let mut room = room();
    room.file("n.md", NOTES);
    room.part(
        "a",
        "n.md",
        SECTION,
        "\n\n    cargo test\n\nand read it\n\n",
    );
    assert_eq!(room.round(), [Act::Write]);
    let put = room.read("n.md");
    assert!(put.contains("## Rules\n\n    cargo test\n"), "{put:?}");
    assert_eq!(room.round(), [Act::Rest]);
    assert_eq!(room.read("n.md"), put);
    assert_eq!(room.taken("a"), [Ok(true)]);
    assert_eq!(room.read("n.md"), NOTES);
}

#[test]
fn a_section_and_a_line_of_tisty_in_one_file_change_and_go_in_any_order() {
    for order in [["a", "b"], ["b", "a"]] {
        let mut room = room();
        room.file("n.md", NOTES);
        room.part("a", "n.md", SECTION, "be kind");
        room.part("b", "n.md", (Kind::Line, "@notes.md"), "@notes.md");
        assert_eq!(room.round(), [Act::Write, Act::Write]);
        assert_eq!(room.round(), [Act::Rest, Act::Rest]);
        room.says("a", "be brief");
        assert_eq!(room.round(), [Act::Write, Act::Rest]);
        for one in order {
            assert_eq!(room.taken(one), [Ok(true)], "{order:?} {one}");
        }
        assert_eq!(room.read("n.md"), NOTES, "{order:?}");
    }
}

#[test]
fn an_item_two_documents_leave_at_once_is_foreseen_to_go() {
    for [first, second] in [["a", "b"], ["b", "a"]] {
        let mut room = room();
        room.file("s.json", SETTINGS);
        room.part(first, "s.json", LIST, "\"ours\"");
        assert_eq!(room.round(), [Act::Write]);
        room.part(second, "s.json", LIST, "\"ours\"");
        assert_eq!(room.round(), [Act::Rest, Act::Note]);
        for doc in [first, second] {
            room.one(doc).file = "t.json".to_owned();
        }
        assert_eq!(room.round(), [Act::Write, Act::Note, Act::Leave]);
        assert_eq!(room.read("s.json"), SETTINGS);
    }
}
