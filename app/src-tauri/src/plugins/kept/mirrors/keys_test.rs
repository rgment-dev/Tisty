use std::path::PathBuf;

use serde_json::json;
use tisty_core::api::syncing::mirror::Book;
use tisty_plugin::calls::mirror::{MirrorCard, MirrorState, MirrorWay, MirrorWhy};
use tisty_plugin::record::Installed;
use tisty_plugin::trust::Provenance;

use crate::plugins::kept::mirrors::clashes::{Shown, may_open};
use crate::plugins::kept::mirrors::here::tests::{EVERY, Room, holding, of_docs};
use crate::plugins::kept::mirrors::list;
use crate::plugins::kept::mirrors::list::Looked;
use crate::plugins::running::mirrors::answering::{let_go, shown};
use crate::plugins::running::mirrors::in_settings;
use tisty_plugin::calls::secrets::PASS;

use super::*;
use crate::plugins::kept::passing::{says, says_going_out};
use tisty_plugin::calls::Refused;

const KEY: &str = "ghp_1234567890abcdefghijklmnopqrstuvwx";
const OTHER: &str = concat!("ghp_", "zyxwvutsrqponmlkjihgfedcba0987654321");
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
    bed_of(words, (true, false), EVERY)
}

fn bed_of(words: &[String], ways: (bool, bool), granted: &[&str]) -> Bed {
    let mut room = Room::new();
    let record = holding(granted);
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
        assert!(matches!(
            told.asks,
            Asks::Keys | Asks::KeysIn | Asks::Covered
        ));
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

    fn readers(&self) -> Readers {
        Readers::in_a_round(
            &self.room.now().1,
            &Outlets::now(&self.record),
            (Toward::In, false),
        )
        .unwrap()
    }

    /// Of what comes from the folder, or of one file of it.
    fn says_in(&self, word: Word, (from, one): (&Source, Option<&Holding>)) {
        let told = self.readers();
        says(&self.private(), HERE, (from, one), word, &told);
    }

    /// The one a round would ask about, or that it covers with nobody asked.
    fn one(&self) -> One {
        let one = |table: &Table<'_>| table.ground.keys().unsaid.take().into_values().next();
        self.on(one).unwrap()
    }

    /// Another of Tisty's own plugins the person has on, as every build opens those.
    fn joins(&self, id: &str, granted: &[&str]) {
        let session = crate::held(&self.room.session);
        session.config.save(&session.paths).unwrap();
        let records = session.paths.plugins().join(tisty_plugin::record::RECORDS);
        std::fs::create_dir_all(&records).unwrap();
        let mut record = holding(granted);
        record.id = id.to_owned();
        record.provenance = Provenance::ReviewedToChangeTisty;
        let bytes = serde_json::to_vec(&record).unwrap();
        std::fs::write(records.join(format!("{id}.json")), bytes).unwrap();
    }
}

/// One file that a document goes to and comes from, once somebody wrote a password in it.
fn comes(granted: &[&str]) -> Bed {
    let mut bed = bed_of(&["# Trip\n".into()], (true, true), granted);
    assert_eq!(bed.rounds(), [Act::Write]);
    bed.outside(&with(KEY));
    bed
}

const PASSES: &[&str] = &["mirror.out", "mirror.in", "docs.read", PASS];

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
    let mut bed = bed_of(&[with(KEY)], (true, true), EVERY);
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
    assert_eq!(bed.rounds(), [ASKED], "another one takes none from it");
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
    let_go(&bed.room.session, on, (&told[0].review, &print)).unwrap();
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
    let end = &card.ends[0];
    assert_eq!((end.why, &end.review), (MirrorWhy::Keys, &None));
    assert_eq!(end.asks, Some(MirrorWay::Out));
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
        turned: false,
    };
    let keys = KeysHere::new(bed.room.now().1, BTreeMap::new(), BTreeMap::new());
    assert_eq!(keys.let_out(&what), Err(Why::Secret));
    assert!(keys.unsaid.borrow().is_empty());
}

#[test]
fn a_password_that_comes_is_covered_at_once_and_its_file_stays_as_the_person_has_it() {
    let mut bed = comes(EVERY);
    let kept = format!("{}more\n", with(KEY));
    bed.outside(&kept);
    assert_eq!(bed.rounds(), [Act::Bring]);
    assert!(bed.doc().contains("more") && !bed.doc().contains(KEY));
    assert_eq!(bed.rounds(), [Act::Rest]);
    bed.types("# Trip\n\nno mark any more\n");
    assert_eq!(bed.rounds(), [Act::Wait(Why::OnlyBack)]);
    assert_eq!(bed.read("0.md").unwrap(), kept);
}

#[test]
fn what_came_covered_is_told_with_how_many_until_the_person_says_something_of_it() {
    let mut bed = comes(EVERY);
    bed.outside(&format!("{}{OTHER}\n", with(KEY)));
    assert!(bed.told(0).is_empty(), "it did not come in yet");
    bed.rounds();
    let told = |bed: &Bed| {
        let all = bed.told(0);
        all.iter()
            .map(|one| (one.asks, one.covered))
            .collect::<Vec<_>>()
    };
    let settings = |bed: &Bed| {
        let all = vec![bed.record.clone()];
        let all = in_settings::told_of(&bed.room.session, &bed.record, |_| all);
        let one = all.unwrap().remove(0);
        (one.covered, one.covers.len(), one.reviews.len())
    };
    assert_eq!(told(&bed), [(Asks::Covered, 2)]);
    assert_eq!(settings(&bed), (2, 1, 0));

    let kept = bed.doc();
    bed.types("# Trip\n\nmine\n");
    assert_eq!(
        told(&bed),
        [(Asks::Covered, 2)],
        "though it does not go out"
    );
    bed.outside("# Trip\n\nno password\n");
    assert_eq!(told(&bed), [(Asks::Choose, 0)], "one question at a time");
    bed.types(&kept);
    bed.outside(&format!("{}{OTHER}\n", with(KEY)));

    for word in [Word::LeftOut, Word::Covered] {
        let asked = bed.asked(0);
        bed.says_in(word, (&asked.from, Some(&asked.all[0])));
        assert!(told(&bed).is_empty(), "{word:?}");
        assert_eq!(settings(&bed), (2, 0, 0));
        assert_eq!((bed.rounds(), bed.doc()), (vec![Act::Rest], kept.clone()));
        kept::let_go(&bed.private(), HERE, PLACE, Some(Toward::In)).unwrap();
    }
    assert_eq!(
        told(&bed),
        [(Asks::Covered, 2)],
        "taken back, it is asked again"
    );
}

#[test]
fn what_a_folder_that_only_comes_in_brought_covered_is_told_too() {
    let mut bed = bed_of(&["# Trip\n".into()], (false, true), EVERY);
    bed.outside("# Trip\n");
    bed.rounds();
    bed.outside(&with(KEY));
    assert_eq!(bed.rounds(), [Act::Bring]);
    for _ in 0..2 {
        let [told] = &bed.told(0)[..] else { panic!() };
        assert_eq!((told.asks, told.covered), (Asks::Covered, 1));
        let all = vec![bed.record.clone()];
        let all = in_settings::told_of(&bed.room.session, &bed.record, |_| all);
        let [one] = &all.unwrap()[..] else { panic!() };
        assert_eq!((one.covered, one.covers.len()), (1, 1));
        assert_eq!(bed.rounds(), [Act::Rest]);
    }
}

#[test]
fn a_password_the_person_writes_in_the_document_is_no_yes_to_its_file() {
    for (granted, more) in [(EVERY, ""), (PASSES, "mine\n")] {
        let mut bed = comes(granted);
        if bed.rounds() == [ASKED] {
            let asked = bed.asked(0);
            bed.says_in(Word::Covered, (&asked.from, Some(&asked.all[0])));
            assert_eq!(bed.rounds(), [Act::Bring]);
        }
        bed.types(&format!("{}{more}", with(KEY)));
        bed.rounds();
        bed.types("# Trip\n\nother\n");
        assert_eq!(bed.rounds(), [Act::Wait(Why::OnlyBack)]);
        assert_eq!(bed.read("0.md"), Some(with(KEY)));
    }
}

#[test]
fn a_plugin_that_turns_a_file_gets_its_password_as_it_is_only_with_a_yes_and_the_permission() {
    for (granted, word, bare) in [
        (EVERY, None, false),
        (EVERY, Some(Word::AsIs), false),
        (PASSES, Some(Word::AsIs), true),
    ] {
        let mut bed = comes(granted);
        bed.rounds();
        let from = bed.one();
        if let Some(word) = word {
            bed.says_in(word, (&from.from, Some(&from.what)));
        }
        // The person wrote it in the document too, which the plugin is not shown.
        let words = with(KEY);
        let root = PathBuf::from(&from.from.mark);
        let at = root.join("0.md");
        let as_it_is = bed.on(|table| {
            let one = &table.things[0];
            let arriving = |turned| Arriving {
                from: one.from,
                doc: one.doc,
                root: &root,
                at: &at,
                had: &words,
                words: words.as_bytes(),
                hides: veiled::Hides::Known,
                turned,
                whole: None,
            };
            let keys = table.ground.keys();
            let open = |said: Result<veiled::Seal, Why>| said.is_ok_and(|seal| !seal.hides());
            [true, false].map(|turned| open(keys.let_in(&arriving(turned))))
        });
        assert_eq!(as_it_is, [bare, true]);
    }
}

#[test]
fn a_plugin_that_makes_a_file_reads_a_password_only_with_the_permission_and_a_yes_that_names_it() {
    let shaped = |granted: &[&str]| {
        let mut bed = bed_of(&[with(KEY)], (true, false), granted);
        let mut union = of_docs(&bed.room, &[&bed.docs[0]], "0.log", (true, false));
        union["shaped"] = json!("lines");
        let record = bed.record.clone();
        bed.room.keeps_as("0", &record, union);
        bed
    };
    let act = |bed: &Bed| bed.on(|table| table.seen[0].act);
    let bed = shaped(EVERY);
    assert_eq!(act(&bed), STAYS);
    assert!(bed.told(0).is_empty());

    let bed = shaped(PASSES);
    assert_eq!(act(&bed), ASKED);
    let asked = bed.asked(0);
    assert_eq!(asked.from.toward, Toward::Shaped);
    let folder = Source {
        toward: Toward::Out,
        ..asked.from.clone()
    };
    says_going_out(&bed.private(), HERE, &folder, None, Word::AsIs);
    assert_eq!(act(&bed), ASKED, "a yes to the folder names no reader");

    let its = Readers::in_a_round(
        &bed.room.now().1,
        &Outlets::now(&bed.record),
        (Toward::Shaped, false),
    );
    let its = its.unwrap();
    let said = |word| {
        let one = (&asked.from, Some(&asked.all[0]));
        says(&bed.private(), HERE, one, word, &its);
        act(&bed)
    };
    assert_eq!(said(Word::LeftOut), STAYS);
    assert_eq!(said(Word::AsIs), Act::Write);
}

#[test]
fn a_file_with_a_password_and_no_document_yet_comes_covered_or_is_asked_about() {
    for (granted, act) in [(EVERY, Act::Bring), (PASSES, ASKED)] {
        let mut bed = bed_of(&[], (false, true), granted);
        bed.outside(&with(KEY));
        let ago = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
        let at = bed.room.folder("notes").join("0.md");
        let file = std::fs::File::options().write(true).open(at).unwrap();
        file.set_modified(ago).unwrap();
        let union = json!({
            "of": {}, "to": [{ "place": "notes", "at": "" }],
            "ways": { "out": false, "back": true }, "comes": true,
        });
        bed.room.keeps(&bed.record.clone(), union);
        let seen = bed.on(|table| table.seen.iter().map(|one| one.act).collect::<Vec<_>>());
        assert_eq!(seen, [act]);
        assert_eq!(bed.one().what.title, "0.md");
    }
}

#[test]
fn a_file_that_cannot_come_covered_is_asked_about_with_its_own_reason() {
    const LINK: &str = "https://h.example/?token=-----BEGIN PRIVATE KEY-----&x=1\n";
    let marked = veiled::veiled(&with(KEY), Hides::Known, &Seal::new([0; 32], "x")).text;
    for (words, why, toward) in [
        (marked.clone(), Why::Marked, Toward::Marked),
        (format!("{marked}{OTHER}\n"), Why::Marked, Toward::Marked),
        (
            format!("{}{LINK}", with(KEY)),
            Why::Showing,
            Toward::Showing,
        ),
    ] {
        for granted in [EVERY, PASSES] {
            let mut bed = comes(granted);
            let waits = [Act::Wait(why)];
            bed.outside(&words);
            assert_eq!(bed.rounds(), waits);
            assert_eq!(bed.told(0)[0].asks, Asks::KeysIn);
            let asked = bed.asked(0);
            assert_eq!(asked.from.toward, toward);
            let one = (&asked.from, Some(&asked.all[0]));
            bed.says_in(Word::LeftOut, one);
            assert_eq!(bed.rounds(), [STAYS]);
            bed.says_in(Word::AsIs, one);
            let (act, doc) = match granted == PASSES {
                true => (Act::Bring, words.clone()),
                false => (waits[0], "# Trip\n".to_owned()),
            };
            assert_eq!((bed.rounds(), bed.doc()), (vec![act], doc));
            assert_eq!(bed.read("0.md"), Some(words.clone()));
            let more = format!("{words}{KEY}more\n");
            bed.outside(&more);
            assert_eq!(bed.rounds(), waits, "another password is asked about");
        }
    }
}

#[test]
fn the_question_names_what_no_mark_covers_and_asks_again_when_there_is_more_of_it() {
    const LINK: &str = "https://h.example/?token=-----BEGIN PRIVATE KEY-----&x=1\n";
    let mut bed = comes(PASSES);
    bed.outside(&format!("{}{LINK}", with(KEY)));
    assert_eq!(bed.rounds(), [Act::Wait(Why::Showing)]);
    let lines = |one: &Holding| one.found.iter().map(|one| one.line).collect::<Vec<_>>();
    assert_eq!(lines(&bed.asked(0).all[0]), [3, 4]);

    let marked = veiled::veiled(&with(KEY), Hides::Known, &Seal::new([0; 32], "x")).text;
    bed.outside(&marked);
    assert_eq!(bed.rounds(), [Act::Wait(Why::Marked)]);
    let asked = bed.asked(0);
    bed.says_in(Word::AsIs, (&asked.from, Some(&asked.all[0])));
    bed.outside(&format!("{marked}{LINK}"));
    assert_eq!(bed.rounds(), [Act::Wait(Why::Marked)]);
    assert_eq!(lines(&bed.asked(0).all[0]), [4]);
}

#[test]
fn a_marked_file_takes_the_place_of_a_password_only_when_the_person_says_it_of_that_file() {
    let marked = veiled::veiled(&with(KEY), Hides::Known, &Seal::new([0; 32], "x")).text;
    let mut bed = comes(PASSES);
    assert_eq!(bed.rounds(), [ASKED]);
    let asked = bed.asked(0);
    bed.says_in(Word::AsIs, (&asked.from, None));
    assert_eq!(bed.rounds(), [Act::Bring]);
    bed.outside(&marked);
    assert_eq!(bed.rounds(), [Act::Wait(Why::Marked)]);
    let asked = bed.asked(0);
    bed.says_in(Word::AsIs, (&asked.from, None));
    assert_eq!(bed.rounds(), [Act::Wait(Why::Marked)]);
    assert_eq!(bed.doc(), with(KEY));
    bed.says_in(Word::AsIs, (&asked.from, Some(&asked.all[0])));
    assert_eq!(bed.rounds(), [Act::Bring]);
    assert_eq!(bed.doc(), marked);
    bed.outside(&format!("{marked}more\n"));
    assert_eq!(bed.rounds(), [Act::Bring], "nothing else is lost");
}

#[test]
fn what_was_said_of_those_no_mark_covers_comes_before_what_was_said_of_the_others() {
    let two = "password: wJalrXUtnFEMIK7MDENGbPxRfiCYEXAMPLEKEY\n".repeat(2);
    let mut bed = comes(PASSES);
    assert_eq!(bed.rounds(), [ASKED]);
    let (of_all, its) = (bed.asked(0).from, bed.asked(0).all);
    bed.outside(&format!("# Trip\n\n{two}"));
    assert_eq!(bed.rounds(), [Act::Wait(Why::Showing)]);
    let asked = bed.asked(0);
    bed.says_in(Word::AsIs, (&of_all, None));
    for (one, act) in [(Some(&asked.all[0]), STAYS), (None, STAYS)] {
        bed.says_in(Word::LeftOut, (&asked.from, one));
        assert_eq!(bed.rounds(), [act]);
        kept::let_go(&bed.private(), HERE, PLACE, Some(Toward::Showing)).unwrap();
    }

    let marked = veiled::veiled(&with(OTHER), Hides::Known, &Seal::new([0; 32], "x")).text;
    bed.says_in(Word::LeftOut, (&of_all, Some(&its[0])));
    bed.outside(&format!("{marked}{KEY}\n"));
    assert_eq!(bed.rounds(), [STAYS]);
}

#[test]
fn what_no_mark_covers_is_asked_about_once_and_again_when_it_changes() {
    let two = "password: wJalrXUtnFEMIK7MDENGbPxRfiCYEXAMPLEKEY\n".repeat(2);
    let mut bed = comes(PASSES);
    let words = format!("# Trip\n\n{two}");
    bed.outside(&words);
    assert_eq!(bed.rounds(), [Act::Wait(Why::Showing)]);
    let asked = bed.asked(0);
    bed.says_in(Word::AsIs, (&asked.from, Some(&asked.all[0])));
    assert_eq!(bed.rounds(), [Act::Bring]);
    kept::let_go(&bed.private(), HERE, PLACE, None).unwrap();
    bed.outside(&format!("{words}more\n"));
    assert_eq!(bed.rounds(), [Act::Bring], "its document says it already");
    bed.outside(&format!("{words}{}", two.replace("wJalr", "xKbms")));
    assert_eq!(bed.rounds(), [Act::Wait(Why::Showing)]);
}

#[test]
fn what_was_said_of_a_whole_folder_holds_for_what_no_mark_covers_too() {
    let words = format!(
        "{}https://h.example/?token=-----BEGIN PRIVATE KEY-----&x=1\n",
        with(KEY)
    );
    for (word, act) in [
        (Word::LeftOut, STAYS),
        (Word::Covered, Act::Wait(Why::Showing)),
        (Word::AsIs, Act::Bring),
    ] {
        let mut bed = comes(PASSES);
        assert_eq!(bed.rounds(), [ASKED]);
        let asked = bed.asked(0);
        bed.says_in(word, (&asked.from, None));
        bed.outside(&words);
        assert_eq!(bed.rounds(), [act]);
    }
}

#[test]
fn without_the_permission_it_can_be_left_out_and_never_comes_as_it_is() {
    let mut bed = comes(EVERY);
    bed.rounds();
    let asked = bed.one();
    assert_eq!(asked.from.toward, Toward::In);
    let one = (&asked.from, Some(&asked.what));
    bed.says_in(Word::AsIs, one);
    bed.rounds();
    assert!(!bed.doc().contains(KEY));
    bed.says_in(Word::LeftOut, one);
    let had = bed.doc();
    bed.outside(&format!("{}later\n", with(KEY)));
    assert_eq!(bed.rounds(), [STAYS]);
    assert_eq!(bed.doc(), had);
}

#[test]
fn with_the_permission_it_waits_and_comes_as_the_person_says() {
    for (word, act) in [
        (Word::Covered, Act::Bring),
        (Word::AsIs, Act::Bring),
        (Word::LeftOut, STAYS),
    ] {
        let mut bed = comes(PASSES);
        assert_eq!(bed.rounds(), [ASKED]);
        let asked = bed.asked(0);
        assert_eq!(asked.all[0].title, "0.md");
        let end = &bed.cards()[0].ends[0];
        assert_eq!((end.why, end.asks), (MirrorWhy::Keys, Some(MirrorWay::In)));
        bed.says_in(word, (&asked.from, Some(&asked.all[0])));
        assert_eq!(bed.rounds(), [act], "{word:?}");
        assert_eq!(bed.doc() == with(KEY), word == Word::AsIs, "{word:?}");
        assert_eq!(bed.read("0.md").unwrap(), with(KEY));
    }
}

#[test]
fn what_may_come_as_it_is_is_covered_again_once_the_plugin_loses_the_permission() {
    let mut bed = comes(PASSES);
    bed.rounds();
    let from = bed.asked(0).from;
    bed.says_in(Word::AsIs, (&from, None));
    bed.record = holding(EVERY);
    assert_eq!(bed.rounds(), [Act::Bring]);
    assert!(!bed.doc().contains(KEY));
    bed.record = holding(PASSES);
    bed.outside(&format!("{}{OTHER}\n", with(KEY)));
    assert_eq!(bed.rounds(), [ASKED], "given back, it is asked anew");
}

#[test]
fn as_it_is_ends_once_somebody_new_reads_the_documents_and_of_a_folder_once_they_could_send_it() {
    let mut bed = comes(PASSES);
    bed.joins("ideas", &["docs.read"]);
    bed.rounds();
    let asked = bed.asked(0);
    bed.says_in(Word::AsIs, (&asked.from, None));
    bed.joins("ideas", &["docs.read", "network.fetch"]);
    assert_eq!(bed.rounds(), [ASKED], "that one connects now");

    let one = (&asked.from, Some(&asked.all[0]));
    bed.says_in(Word::AsIs, (&asked.from, None));
    assert_eq!(bed.rounds(), [ASKED], "never of a folder with somebody so");
    bed.says_in(Word::AsIs, one);
    bed.joins("diary", &["docs.read"]);
    assert_eq!(bed.rounds(), [ASKED], "nobody told the person of that one");
    bed.says_in(Word::AsIs, one);
    assert_eq!(bed.rounds(), [Act::Bring]);
    assert_eq!(bed.doc(), with(KEY));
}

#[test]
fn a_file_that_comes_with_another_password_since_the_yes_is_asked_about_again() {
    let mut bed = comes(PASSES);
    bed.rounds();
    let asked = bed.asked(0);
    bed.says_in(Word::AsIs, (&asked.from, Some(&asked.all[0])));
    bed.rounds();
    bed.outside(&format!("{}more\n", with(KEY)));
    assert_eq!(bed.rounds(), [Act::Bring], "the same one, with other words");
    let had = bed.doc();
    bed.outside(&format!("{}{OTHER}\n", with(KEY)));
    assert_eq!(bed.rounds(), [ASKED]);
    assert_eq!(bed.doc(), had);
}

#[test]
fn a_document_that_has_a_password_is_asked_about_though_its_folder_was_said_to_come_covered() {
    let mut bed = comes(PASSES);
    bed.rounds();
    let asked = bed.asked(0);
    bed.says_in(Word::AsIs, (&asked.from, Some(&asked.all[0])));
    assert_eq!(bed.rounds(), [Act::Bring]);
    bed.says_in(Word::Covered, (&asked.from, None));
    bed.outside(&format!("{}{OTHER}\n", with(KEY)));
    assert_eq!((bed.rounds(), bed.doc()), (vec![ASKED], with(KEY)));
    let asked = bed.asked(0);
    bed.says_in(Word::Covered, (&asked.from, Some(&asked.all[0])));
    assert_eq!(bed.rounds(), [Act::Bring]);
    assert!(!bed.doc().contains(KEY));
}

#[test]
fn a_file_left_out_waits_for_the_person_when_its_password_changes() {
    for of_all in [false, true] {
        let mut bed = comes(EVERY);
        bed.rounds();
        let (asked, had) = (bed.one(), bed.doc());
        bed.says_in(Word::LeftOut, (&asked.from, Some(&asked.what)));
        if of_all {
            bed.says_in(Word::Covered, (&asked.from, None));
        }
        bed.outside(&format!("{}later\n", with(OTHER)));
        assert_eq!((bed.rounds(), bed.doc()), (vec![ASKED], had));
    }
}

#[test]
fn what_came_covered_is_told_while_its_plugin_may_not_write_out() {
    let mut bed = comes(EVERY);
    bed.rounds();
    bed.types("# Trip\n\nmine\n");
    bed.record = holding(&["mirror.in", "docs.read"]);
    let [told] = &bed.told(0)[..] else { panic!() };
    assert_eq!((told.asks, told.covered), (Asks::Covered, 1));
}

#[test]
fn what_came_covered_to_a_document_is_told_of_that_one_alone() {
    let mut bed = comes(EVERY);
    bed.rounds();
    let told = bed.on(|table| {
        let one = &table.things[0];
        let other = Thing {
            doc: "another",
            ..one.clone()
        };
        [one, &other].map(|one| covered(table.book, one))
    });
    assert_eq!(told, [1, 0]);
}

#[test]
fn what_is_said_of_what_comes_is_of_one_computer_and_not_of_what_goes() {
    let (mut here, mut there) = (comes(PASSES), comes(PASSES));
    here.rounds();
    let asked = here.asked(0);
    here.says_in(Word::AsIs, (&asked.from, Some(&asked.all[0])));
    assert_eq!(here.rounds(), [Act::Bring]);
    assert_eq!(there.rounds(), [ASKED]);
    here.types(&format!("{}typed\n", with(KEY)));
    assert_eq!(here.rounds(), [ASKED]);
    assert_eq!(here.asked(0).from.toward, Toward::Out);
}
