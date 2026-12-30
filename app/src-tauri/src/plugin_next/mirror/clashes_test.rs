use serde_json::json;
use tisty_plugin::calls::mirror::{MirrorCard, MirrorMay, MirrorState};

use super::super::here::tests::{EVERY, Room, holding, of_docs};
use super::*;

const KEY: &str = "ghp_1234567890abcdefghijklmnopqrstuvwx";

struct Bed {
    room: Room,
    record: Installed,
    doc: String,
    at: std::path::PathBuf,
}

/// A document and a file it never wrote, which say something else.
fn torn(record: Installed, uses: &[&str], ways: (bool, bool), words: &str) -> Bed {
    let mut room = Room::new();
    let doc = room.writes("# Trip\n\nmine\n");
    let folder = room.folder("notes");
    room.gives("notes", &folder, uses);
    let at = folder.join("Trip.md");
    std::fs::write(&at, words).unwrap();
    let union = of_docs(&room, &[&doc], "{title}.md", ways);
    room.keeps(&record, union);
    Bed {
        room,
        record,
        doc,
        at,
    }
}

fn both_ways() -> Bed {
    let uses = ["out", "in"];
    torn(holding(EVERY), &uses, (true, true), "# Trip\n\ntheirs\n")
}

impl Bed {
    fn cards(&self) -> Vec<MirrorCard> {
        let looked = Looked::of(&self.room.session);
        self.room.asks(&self.record, |ground| {
            list::cards(&looked, ground, &self.record, &self.room.book).unwrap()
        })
    }

    fn review(&self) -> String {
        self.cards()[0].review.clone().unwrap()
    }

    fn on<T>(&self, look: impl FnOnce(&Table<'_>) -> T) -> T {
        let looked = Looked::of(&self.room.session);
        let (book, records) = (&self.room.book, [self.record.clone()]);
        self.room.asks(&self.record, |ground| {
            let laid = ground.laid(&looked.state, &looked.here, book);
            look(&Table::of((&looked, ground, book), &records, &laid.due))
        })
    }

    fn shown(&self) -> ClashShown {
        let review = self.review();
        self.on(|table| table.shown(&review, false)).unwrap()
    }

    fn says(&self) -> String {
        std::fs::read_to_string(&self.at).unwrap()
    }
}

fn saw(shown: &ClashShown) -> Seen {
    Seen {
        here: shown.here.clone(),
        there: shown.there.clone(),
    }
}

#[test]
fn the_person_is_shown_both_and_what_they_keep_is_done_by_the_next_round() {
    let mut bed = both_ways();
    let [card] = &bed.cards()[..] else { panic!() };
    assert_eq!(card.state, MirrorState::ChangedOutside);
    assert!(card.may.contains(&MirrorMay::Review));

    let shown = bed.shown();
    assert_eq!((shown.by.as_str(), shown.title.as_str()), ("One", "Trip"));
    assert_eq!(
        (shown.place.as_str(), shown.file.as_str()),
        ("Notes", "Trip.md")
    );
    assert_eq!(shown.why, "stranger");
    assert!(shown.doc.may && shown.file_kept.may);
    let lines: Vec<_> = shown
        .looked
        .lines
        .iter()
        .map(|one| (one.side, one.text.as_str()))
        .collect();
    assert!(lines.contains(&("tisty", "mine")) && lines.contains(&("file", "theirs")));

    let review = bed.review();
    let (_, told) = bed
        .on(|table| table.answered(&review, Keep::Doc, &saw(&shown)))
        .unwrap();
    let at = bed.on(|table| table.seen[0].at.clone());
    bed.room.book.answer(Spot::from(at.as_path()), told);
    assert_eq!(bed.says(), "# Trip\n\ntheirs\n", "saying it writes nothing");
    let record = bed.record.clone();
    bed.room.rounds(&record);
    assert_eq!(bed.says(), "# Trip\n\nmine\n");
    assert_eq!(bed.cards()[0].review, None);
}

#[test]
fn a_choice_is_for_the_words_the_person_saw_and_for_no_others() {
    let bed = both_ways();
    let (review, shown) = (bed.review(), bed.shown());
    std::fs::write(&bed.at, "# Trip\n\nlater\n").unwrap();
    let told = bed.on(|table| table.answered(&review, Keep::Doc, &saw(&shown)));
    assert_eq!(told.unwrap_err().code, "reviewChanged");
    assert_eq!(bed.review(), review, "it goes on being the same one");

    std::fs::write(&bed.at, "# Trip\n\nmine\n").unwrap();
    let told = bed.on(|table| table.shown(&review, false));
    assert_eq!(told.unwrap_err().code, "clashGone");
}

#[test]
fn only_what_its_mirror_may_do_is_offered() {
    let words = "# Trip\n\ntheirs\n";
    let uses = ["out", "read"];
    let record = holding(&["mirror.out", "files.read", "docs.read"]);
    let bed = torn(record, &uses, (true, false), words);
    let (review, shown) = (bed.review(), bed.shown());
    assert!(shown.doc.may && !shown.file_kept.may);
    let told = bed.on(|table| table.answered(&review, Keep::File, &saw(&shown)));
    assert_eq!(told.unwrap_err().code, "clashNotThat");
}

#[test]
fn who_may_not_know_what_the_file_says_is_told_of_no_clash() {
    let bed = torn(
        holding(EVERY),
        &["out"],
        (true, false),
        "# Trip\n\ntheirs\n",
    );
    let [card] = &bed.cards()[..] else { panic!() };
    assert_eq!((card.state, &card.review), (MirrorState::ToWrite, &None));
    assert!(!card.may.contains(&MirrorMay::Review));

    let no_docs = holding(&["mirror.out", "mirror.in"]);
    let bed = torn(no_docs, &["out", "in"], (true, true), "# Trip\n\ntheirs\n");
    assert!(bed.cards().iter().all(|card| card.review.is_none()));
}

#[test]
fn what_it_tells_the_plugin_says_nothing_of_the_words_and_is_not_made_up() {
    let bed = both_ways();
    let said = json!(bed.cards()).to_string();
    for words in ["mine", "theirs"] {
        assert!(!said.contains(words), "{said}");
    }
    let shown = bed.shown();
    assert!(!said.contains(&shown.here) && !said.contains(&shown.there));
    let guessed = name("one.example/notes/notes", &bed.doc, &bed.at);
    assert_ne!(bed.review(), guessed);
}

#[test]
fn a_key_is_covered_until_the_person_asks_to_see_it() {
    let words = format!("# Trip\n\ntoken: {KEY}\n");
    let bed = torn(holding(EVERY), &["out", "in"], (true, true), &words);
    let (review, shown) = (bed.review(), bed.shown());
    assert!(shown.veiled && !json!(shown).to_string().contains(KEY));
    let bared = bed.on(|table| table.shown(&review, true)).unwrap();
    assert!(!bared.veiled && json!(bared).to_string().contains(KEY));
}

#[test]
fn a_document_tells_the_person_of_its_own_and_of_no_other() {
    let mut bed = both_ways();
    let other = bed.room.doc("Other");
    let told = bed.on(|table| table.told(&bed.doc));
    assert_eq!(told.len(), 1);
    assert_eq!(
        (told[0].review.clone(), told[0].file.as_str()),
        (bed.review(), "Trip.md")
    );
    assert_eq!(bed.on(|table| table.told(&other)), []);
}
