use serde_json::json;
use tisty_core::api::syncing::mirror::Book;
use tisty_plugin::calls::mirror::{MirrorCard, MirrorState};
use tisty_plugin::record::Installed;

use super::super::clashes::{Shown, may_open, shown};
use super::super::here::tests::{EVERY, Room, holding, of_docs};
use super::super::{in_settings, list};
use super::*;
use crate::plugin_passing::says_going_out;

const KEY: &str = "ghp_1234567890abcdefghijklmnopqrstuvwx";
const OTHER: &str = "ghp_zyxwvutsrqponmlkjihgfedcba0987654321";
const HERE: &str = "one.example";
const PLACE: &str = "place notes";

struct Bed {
    room: Room,
    record: Installed,
    docs: Vec<String>,
}

fn with(key: &str) -> String {
    format!("# Trip\n\n{key}\n")
}

/// Each document in a file of its own name, `0.md` the first.
fn bed(words: &[String]) -> Bed {
    bed_of(words, (true, false))
}

fn bed_of(words: &[String], ways: (bool, bool)) -> Bed {
    let mut room = Room::new();
    let record = holding(EVERY);
    let docs: Vec<_> = words.iter().map(|one| room.writes(one)).collect();
    room.gives("notes", &room.folder("notes"), &["out", "in", "read"]);
    for (nth, doc) in docs.iter().enumerate() {
        let union = of_docs(&room, &[doc], &format!("{nth}.md"), ways);
        room.keeps_as(&nth.to_string(), &record, union);
    }
    Bed { room, record, docs }
}

impl Bed {
    fn on<T>(&self, look: impl FnOnce(&Table<'_>) -> T) -> T {
        let looked = Looked::of(&self.room.session);
        let (book, records) = (&self.room.book, [self.record.clone()]);
        self.room.asks(&self.record, |ground| {
            let laid = ground.laid(&looked.state, &looked.here, book);
            look(&Table::of((&looked, ground, book), &records, &laid.due))
        })
    }

    fn cards(&self) -> Vec<MirrorCard> {
        let looked = Looked::of(&self.room.session);
        self.room.asks(&self.record, |ground| {
            list::cards(&looked, ground, &self.record, &self.room.book).unwrap()
        })
    }

    fn told(&self, nth: usize) -> Vec<ClashTold> {
        self.on(|table| table.told(&self.docs[nth]))
    }

    /// What the person is asked about, from the notice of that document.
    fn asked(&self, nth: usize) -> Unsaid {
        let [told] = &self.told(nth)[..] else {
            panic!()
        };
        assert_eq!(told.asks, Asks::Keys);
        self.on(|table| table.unsaid(&told.review)).unwrap()
    }

    fn private(&self) -> PathBuf {
        self.room.now().1.private()
    }

    fn says(&self, word: Word, asked: &Unsaid) {
        for one in &asked.all {
            says_going_out(&self.private(), HERE, &asked.from, Some(one), word);
        }
    }

    fn rounds(&mut self) -> Vec<Act> {
        let record = self.record.clone();
        let stood = self.room.rounds(&record);
        stood.into_iter().map(|one| one.act).collect()
    }

    fn read(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.room.folder("notes").join(name)).ok()
    }

    fn types(&self, words: &str) {
        self.room.types(&self.docs[0], words);
    }

    fn outside(&self, words: &str) {
        std::fs::write(self.room.folder("notes").join("0.md"), words).unwrap();
    }

    fn doc(&self) -> String {
        let docs = self.room.now().1.docs();
        std::fs::read_to_string(tisty_core::docs::resolve(&docs, &self.docs[0]).unwrap()).unwrap()
    }
}

const ASKED: Act = Act::Wait(Why::Keys);
const STAYS: Act = Act::Wait(Why::Secret);

#[test]
fn all_that_waits_to_go_to_a_folder_is_asked_about_at_once_and_goes_as_it_is_with_a_yes() {
    let mut bed = bed(&[with(KEY), with(OTHER), "# Trip\n".into()]);
    assert_eq!(bed.rounds(), [ASKED, ASKED, Act::Write]);
    assert_eq!(bed.read("0.md"), None);
    let asked = bed.asked(1);
    assert_eq!(asked.plugin, HERE);
    assert_eq!(
        (asked.from.place.as_str(), asked.from.title.as_str()),
        (PLACE, "Notes")
    );
    let titles: Vec<_> = asked.all.iter().map(|one| one.title.as_str()).collect();
    assert_eq!(
        titles,
        ["1.md", "0.md"],
        "the one it was opened from goes first"
    );
    assert_eq!(asked.all[0].found[0].line, 3);

    bed.says(Word::AsIs, &asked);
    assert_eq!(bed.rounds(), [Act::Write, Act::Write, Act::Rest]);
    assert_eq!(bed.read("0.md").unwrap(), with(KEY));
    assert!(bed.told(0).is_empty());
}

#[test]
fn what_is_not_to_go_leaves_its_file_as_it_was_until_the_person_takes_that_back() {
    let mut bed = bed(&["# Trip\n".into()]);
    bed.rounds();
    bed.types(&with(KEY));
    let asked = bed.asked(0);
    bed.says(Word::LeftOut, &asked);
    assert_eq!(bed.rounds(), [STAYS]);
    assert_eq!(bed.read("0.md").unwrap(), "# Trip\n");
    assert!(bed.told(0).is_empty());
    assert_eq!(bed.cards()[0].state, MirrorState::Cannot);

    kept::let_go(&bed.private(), HERE, PLACE, Some(Toward::Out)).unwrap();
    assert_eq!(bed.rounds(), [ASKED]);
    assert_eq!(bed.told(0).len(), 1);
}

#[test]
fn a_file_with_another_password_since_the_yes_is_asked_about_again() {
    let mut bed = bed(&[with(KEY)]);
    bed.says(Word::AsIs, &bed.asked(0));
    bed.rounds();
    bed.types(&format!("{}\nmore\n", with(KEY)));
    assert_eq!(bed.rounds(), [Act::Write], "the same one, with other words");
    let was = bed.read("0.md");
    bed.types(&format!("{}\n{OTHER}\n", with(KEY)));
    assert_eq!(bed.rounds(), [ASKED]);
    assert_eq!(bed.read("0.md"), was);
}

#[test]
fn a_file_edited_outside_comes_back_with_the_password_that_was_let_out_in_it() {
    let mut bed = bed_of(&[with(KEY)], (true, true));
    bed.says(Word::AsIs, &bed.asked(0));
    assert_eq!(bed.rounds(), [Act::Write]);
    let edited = format!("{}more\n", with(KEY));
    bed.outside(&edited);
    assert_eq!(bed.rounds(), [Act::Bring]);
    assert_eq!(bed.doc(), edited);
    bed.types(&format!("{edited}mine\n"));
    assert_eq!(bed.rounds(), [Act::Write], "and it still goes out");
    assert_eq!(bed.read("0.md").unwrap(), format!("{edited}mine\n"));

    bed.outside(&format!("{}\n{OTHER}\n", with(KEY)));
    assert_eq!(bed.rounds(), [STAYS], "another one takes none from it");
    assert_eq!(bed.doc(), format!("{edited}mine\n"));
}

#[test]
fn what_is_said_of_a_folder_is_for_all_that_goes_there_and_ends_when_it_leads_elsewhere() {
    let mut bed = bed(&[with(KEY)]);
    let from = bed.asked(0).from;
    says_going_out(&bed.private(), HERE, &from, None, Word::AsIs);
    assert_eq!(bed.rounds(), [Act::Write]);
    bed.types(&with(OTHER));
    assert_eq!(bed.rounds(), [Act::Write]);

    let elsewhere = bed.room.folder("elsewhere");
    bed.room.gives("notes", &elsewhere, &["out", "in", "read"]);
    let union = of_docs(&bed.room, &[&bed.docs[0]], "0.md", (true, false));
    let record = bed.record.clone();
    bed.room.keeps_as("0", &record, union);
    assert_eq!(bed.rounds(), [ASKED]);
}

#[test]
fn a_yes_is_of_one_computer_and_the_other_ones_ask_on_their_own() {
    let mut here = bed(&[with(KEY)]);
    let mut there = bed(&[with(KEY)]);
    here.says(Word::AsIs, &here.asked(0));
    assert_eq!(
        (here.rounds(), there.rounds()),
        (vec![Act::Write], vec![ASKED])
    );
}

#[test]
fn a_document_that_waits_for_its_first_yes_gets_it_and_then_its_password_is_asked_about() {
    let mut bed = bed(&[with(KEY)]);
    let mut union = of_docs(&bed.room, &[&bed.docs[0]], "0.md", (true, false));
    union["first"] = json!(true);
    let record = bed.record.clone();
    bed.room.keeps_as("0", &record, union);
    let told = bed.told(0);
    assert_eq!((told.len(), told[0].asks), (1, Asks::Out));
    let yes = bed
        .on(|table| table.yes_shown(&told[0].review, false))
        .unwrap();
    let said = serde_json::to_value(&yes).unwrap();
    assert_eq!(said["yes"]["may"], true);
    let print = said["print"].as_str().unwrap().to_owned();
    bed.room.book.keep(&bed.room.now().1.mirrors()).unwrap();
    let on = |_: &Looked| vec![record.clone()];
    super::super::yeses::settled(&bed.room.session, on, (&told[0].review, &print)).unwrap();
    let (_, paths) = bed.room.now();
    bed.room.book = Book::open(&paths.mirrors(), &tisty_core::machine::here().unwrap()).unwrap();
    assert_eq!(bed.rounds(), [ASKED]);
    bed.says(Word::AsIs, &bed.asked(0));
    assert_eq!(bed.rounds(), [Act::Write]);
}

#[test]
fn the_plugin_reads_that_it_waits_and_cannot_open_the_question() {
    let bed = bed(&[with(KEY)]);
    bed.room
        .book
        .clone()
        .keep(&bed.room.now().1.mirrors())
        .unwrap();
    let [card] = &bed.cards()[..] else { panic!() };
    assert_eq!(card.state, MirrorState::Waiting);
    let looked = Looked::of(&bed.room.session);
    assert_eq!(card.said, list::says(looked.lang, "keys"));
    assert_eq!(card.review, None);
    let review = bed.told(0)[0].review.clone();
    let asked = serde_json::from_value(json!({ "review": review })).unwrap();
    let opened = may_open(&bed.room.session, &bed.record, &asked);
    assert_eq!(opened.map_err(|one| one.why), Err(Refused::Missing));
    let on = |_: &Looked| vec![bed.record.clone()];
    let here = shown(&bed.room.session, on, (&review, false)).unwrap();
    assert!(matches!(here, Shown::Keys { .. }));
}

#[test]
fn settings_tells_what_waits_for_its_password_as_something_to_decide() {
    let bed = bed(&[with(KEY)]);
    let looked = Looked::of(&bed.room.session);
    let given = crate::plugins::kept::placed::read(&looked.paths.private(), HERE).unwrap();
    let all = bed.room.asks(&bed.record, |ground| {
        in_settings::kept(&looked, ground, &bed.record, &given, &bed.room.book)
    });
    assert_eq!(all[0].said, list::says(looked.lang, "keys"));
    assert!(all[0].waits && all[0].decides);
    assert_eq!(all[0].reviews, [bed.told(0)[0].review.clone()]);
}

#[test]
fn a_password_that_could_not_be_shown_whole_is_never_asked_about() {
    let bed = bed(&[with(KEY)]);
    let words = format!("{KEY}\0");
    let what = Leaving {
        from: "one.example/0/notes",
        doc: "a",
        root: bed.room.away.path(),
        at: &bed.room.away.path().join("a.md"),
        part: None,
        words: words.as_bytes(),
    };
    let keys = KeysOut::new(bed.private(), BTreeMap::new());
    assert_eq!(keys.let_out(&what), Err(Why::Secret));
    assert!(keys.unsaid.borrow().is_empty());
}
