use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use tisty_plugin::calls::files::{PlaceKind, PlaceUse};
use tisty_plugin::placed::Placed;

use super::readers::{Reader, Way};
use super::*;
use crate::plugins::kept::placed::{lasting as lasting_places, taken_away};
use crate::plugins::running::placed::{given, unsaid_and_stopped};

const LONG: Duration = Duration::from_secs(10);

struct Lab {
    passing: Passing,
    private: tempfile::TempDir,
    readers: Mutex<Option<Readers>>,
    asking: Mutex<Vec<bool>>,
}

struct Heed {
    words: Vec<Word>,
    asked: Vec<Shown>,
}

fn who() -> Who {
    Who {
        id: "home-board".to_owned(),
        name: "Home".to_owned(),
        provenance: "reviewed",
    }
}

fn thing(about: &str) -> Holding {
    Holding {
        about: about.to_owned(),
        title: about.to_owned(),
        found: vec![Found {
            named: "password".to_owned(),
            line: 1,
        }],
        keys: [about.to_owned()].into(),
    }
}

fn source(place: &str, stays: bool) -> Source {
    Source {
        toward: Toward::Read,
        place: place.to_owned(),
        title: place.to_owned(),
        mark: "there".to_owned(),
        kind: if stays {
            SourceKind::Folder
        } else {
            SourceKind::Talk
        },
        stays,
    }
}

fn folder(place: &str) -> Source {
    source(place, true)
}

fn talk(place: &str) -> Source {
    source(place, false)
}

fn sends() -> Readers {
    Readers {
        own: Reader {
            ways: [Way::Sites].into(),
            ..Reader::default()
        },
        ..Readers::default()
    }
}

fn grown() -> [(&'static str, Readers); 5] {
    let mut way = Readers::default();
    way.own.ways.insert(Way::Writes);
    let mut site = Readers::default();
    site.own.sites.insert("example.org".to_owned());
    let mut other = Readers::default();
    other.others.insert("other".to_owned(), Reader::default());
    let agents = Readers {
        agents: true,
        ..Readers::default()
    };
    let travels = Readers {
        travels: true,
        ..Readers::default()
    };
    [
        ("way", way),
        ("site", site),
        ("plugin", other),
        ("agents", agents),
        ("travels", travels),
    ]
}

fn says(word: Word) -> impl Fn(&Shown) -> (Word, bool) {
    move |_| (word, false)
}

fn lasting(word: Word) -> impl Fn(&Shown) -> (Word, bool) {
    move |_| (word, true)
}

fn until(ready: impl Fn() -> bool) {
    let began = Instant::now();
    while !ready() {
        assert!(began.elapsed() < LONG, "never ready");
        std::thread::sleep(Duration::from_millis(10));
    }
}

impl Lab {
    fn new() -> Self {
        Self {
            passing: Passing::default(),
            private: tempfile::tempdir().unwrap(),
            readers: Mutex::new(Some(Readers::default())),
            asking: Mutex::default(),
        }
    }

    fn now_read_by(&self, readers: Option<Readers>) {
        *self.readers.lock().unwrap() = readers;
    }

    fn door(
        &self,
        page: Option<&str>,
        all: &[Holding],
        from: &Source,
        tell: &dyn Fn(),
        stopped: &dyn Fn() -> bool,
    ) -> Result<Vec<Word>, Refused> {
        let readers = || self.readers.lock().unwrap().clone();
        let door = Asking {
            passing: &self.passing,
            private: self.private.path(),
            readers: &readers,
            offered: &|| from.toward.offers(true),
            heard: Heard {
                tell,
                stopped,
                asking: &|now| self.asking.lock().unwrap().push(now),
            },
        };
        door.said_of(who(), page, all, from)
    }

    fn read(
        &self,
        page: Option<&str>,
        all: &[Holding],
        from: &Source,
        answers: &dyn Fn(&Shown) -> (Word, bool),
    ) -> Heed {
        let asked = Mutex::new(Vec::new());
        let began = Instant::now();
        let tell = || {
            let Some(shown) = self.passing.now() else {
                return;
            };
            let (word, lasting) = answers(&shown);
            std::thread::scope(|all| {
                let answer = || self.passing.answer(&shown.ticket, Some(word), lasting);
                assert!(all.spawn(answer).join().unwrap());
            });
            asked.lock().unwrap().push(shown);
        };
        let words = self.door(page, all, from, &tell, &|| began.elapsed() > LONG);
        Heed {
            words: words.unwrap(),
            asked: asked.into_inner().unwrap(),
        }
    }

    fn one(&self, about: &str, from: &Source, answers: &dyn Fn(&Shown) -> (Word, bool)) -> Heed {
        self.read(Some("page"), &[thing(about)], from, answers)
    }

    fn review(
        &self,
        passes: bool,
        all: &[Holding],
        from: &Source,
        answers: &dyn Fn(&Shown) -> (Option<Word>, bool),
    ) -> (Result<Word, Refused>, usize) {
        let (said, asked) = self.review_each(passes, all, from, answers);
        let one = said.map(|words| {
            assert_eq!(words, vec![words[0]; all.len()]);
            words[0]
        });
        (one, asked)
    }

    fn review_each(
        &self,
        passes: bool,
        all: &[Holding],
        from: &Source,
        answers: &dyn Fn(&Shown) -> (Option<Word>, bool),
    ) -> (Result<Vec<Word>, Refused>, usize) {
        let asked = AtomicUsize::new(0);
        let began = Instant::now();
        let tell = || {
            let Some(shown) = self.passing.now() else {
                return;
            };
            asked.fetch_add(1, Ordering::SeqCst);
            assert_eq!(shown.words, from.toward.offers(passes));
            let (word, lasting) = answers(&shown);
            assert!(self.passing.answer(&shown.ticket, word, lasting));
        };
        let door = Asking {
            passing: &self.passing,
            private: self.private.path(),
            readers: &|| self.readers.lock().unwrap().clone(),
            offered: &|| from.toward.offers(passes),
            heard: Heard {
                tell: &tell,
                stopped: &|| began.elapsed() > LONG,
                asking: &|_| (),
            },
        };
        (door.reviewed(who(), all, from), asked.into_inner())
    }

    fn kept(&self) -> Vec<Kept> {
        kept::all(self.private.path(), "home-board").unwrap()
    }
}

#[test]
fn each_word_comes_back_and_a_page_is_asked_once_of_the_same_thing() {
    for word in [Word::Covered, Word::LeftOut, Word::AsIs] {
        let lab = Lab::new();
        let from = folder("notes");
        let first = lab.one("a", &from, &says(word));
        assert_eq!((first.words, first.asked.len()), (vec![word], 1));

        let again = lab.one("a", &from, &says(Word::Covered));
        assert_eq!((again.words, again.asked.len()), (vec![word], 0));

        let other = lab.read(Some("another"), &[thing("a")], &from, &says(word));
        assert_eq!((other.words, other.asked.len()), (vec![word], 1));
    }
}

#[test]
fn what_is_left_out_of_a_read_is_left_out_of_all_that_is_sent_and_nobody_is_asked() {
    let from = folder("notes");
    let out = |lab: &Lab, plugin: &str, about: &str| {
        let now = Readers::default();
        let private = lab.private.path();
        lab.passing
            .left_out(private, plugin, (&thing(about), &from), &now)
    };
    for (word, left) in [
        (Word::LeftOut, true),
        (Word::Covered, false),
        (Word::AsIs, false),
    ] {
        let lab = Lab::new();
        assert!(!out(&lab, "home-board", "a"), "nothing was said");
        lab.one("a", &from, &says(word));
        assert_eq!(out(&lab, "home-board", "a"), left);
        assert!(!out(&lab, "home-board", "b") && !out(&lab, "other", "a"));
        lab.one("c", &from, &lasting(word));
        assert_eq!(out(&lab, "home-board", "d"), left, "the whole place");
    }
}

#[test]
fn its_place_is_left_to_others_only_while_the_person_is_asked() {
    let lab = Lab::new();
    let from = folder("notes");
    let during = |_: &Shown| {
        assert_eq!(*lab.asking.lock().unwrap(), [true]);
        (Word::Covered, false)
    };
    lab.one("a", &from, &during);
    assert_eq!(*lab.asking.lock().unwrap(), [true, false]);
    lab.one("a", &from, &says(Word::AsIs));
    assert_eq!(lab.asking.lock().unwrap().len(), 2);
}

#[test]
fn what_a_page_only_watches_is_covered_and_asks_nobody() {
    let lab = Lab::new();
    let from = folder("notes");
    lab.one("a", &from, &says(Word::AsIs));
    for about in ["a", "b"] {
        let watched = lab.read(None, &[thing(about)], &from, &says(Word::AsIs));
        assert_eq!(
            (watched.words, watched.asked.len()),
            (vec![Word::Covered], 0)
        );
    }
}

#[test]
fn one_stopped_while_asked_takes_the_question_away_and_counts_as_a_no() {
    let lab = Lab::new();
    let from = folder("notes");
    for about in ["a", "b", "c"] {
        let ticket = Mutex::new(None);
        let tell = || {
            if let Some(shown) = lab.passing.now() {
                *ticket.lock().unwrap() = Some(shown.ticket);
            }
        };
        let stopped = || lab.passing.now().is_some();
        let done = lab.door(Some("page"), &[thing(about)], &from, &tell, &stopped);

        assert_eq!(done, Err(Refused::Cancelled));
        assert!(lab.passing.now().is_none());
        let ticket = ticket.into_inner().unwrap().unwrap();
        assert!(!lab.passing.answer(&ticket, Some(Word::AsIs), false));
    }
    let again = lab.one("a", &from, &says(Word::AsIs));
    assert_eq!((again.words, again.asked.len()), (vec![Word::Covered], 0));
    let tired = lab.one("d", &from, &says(Word::AsIs));
    assert_eq!((tired.words, tired.asked.len()), (vec![Word::Covered], 0));
}

#[test]
fn three_noes_in_a_row_tire_a_plugin_and_anything_else_starts_the_count_again() {
    let lab = Lab::new();
    let from = folder("notes");
    let no = |about: &str, word: Word| lab.one(about, &from, &says(word)).asked.len();
    assert_eq!(no("a", Word::Covered) + no("b", Word::LeftOut), 2);
    assert_eq!(no("c", Word::AsIs), 1);
    assert_eq!(no("d", Word::Covered) + no("e", Word::LeftOut), 2);
    let kept = lab.one("f", &folder("kept"), &lasting(Word::Covered));
    assert_eq!(kept.asked.len(), 1);
    assert_eq!(no("g", Word::Covered) + no("h", Word::Covered), 2);
    assert_eq!(no("i", Word::LeftOut), 1);

    let tired = lab.one("j", &from, &says(Word::AsIs));
    assert_eq!((tired.words, tired.asked.len()), (vec![Word::Covered], 0));
}

#[test]
fn as_it_is_is_covered_and_not_remembered_when_more_could_read_it_by_the_answer() {
    for (what, more) in grown() {
        for lasts in [false, true] {
            let lab = Lab::new();
            let from = folder("notes");
            let meanwhile = |_: &Shown| {
                lab.now_read_by(Some(more.clone()));
                (Word::AsIs, lasts)
            };
            let heard = lab.one("a", &from, &meanwhile);
            assert_eq!(heard.words, [Word::Covered], "{what}");
            assert!(lab.kept().is_empty(), "{what}");

            lab.now_read_by(Some(Readers::default()));
            let after = lab.one("a", &from, &says(Word::AsIs));
            assert_eq!(after.words, [Word::Covered], "{what}");
        }
    }
}

#[test]
fn nothing_is_given_when_the_plugin_may_no_longer_have_any() {
    let lab = Lab::new();
    let from = folder("notes");
    let taken = |_: &Shown| {
        lab.now_read_by(None);
        (Word::AsIs, false)
    };
    assert_eq!(lab.one("a", &from, &taken).words, [Word::Covered]);

    let after = lab.one("b", &from, &says(Word::AsIs));
    assert_eq!((after.words, after.asked.len()), (vec![Word::Covered], 0));
}

#[test]
fn one_given_as_it_is_is_asked_again_once_there_is_a_new_way_out() {
    for (what, more) in grown() {
        let lab = Lab::new();
        let from = folder("notes");
        lab.one("a", &from, &says(Word::AsIs));
        lab.now_read_by(Some(more));
        let again = lab.one("a", &from, &says(Word::LeftOut));
        assert_eq!(
            (again.words, again.asked.len()),
            (vec![Word::LeftOut], 1),
            "{what}"
        );
    }
}

#[test]
fn as_it_is_never_lasts_when_somebody_could_send_it_away() {
    let mut others = Readers::default();
    let sender = sends().own;
    others.others.insert("other".to_owned(), sender);
    let agents = Readers {
        agents: true,
        ..Readers::default()
    };
    for readers in [sends(), others, agents] {
        let lab = Lab::new();
        lab.now_read_by(Some(readers));
        let from = folder("notes");
        let first = lab.one("a", &from, &lasting(Word::AsIs));
        assert!(!first.asked[0].lasts);
        assert_eq!(first.words, [Word::AsIs]);
        assert!(lab.kept().is_empty());
        assert_eq!(lab.one("b", &from, &says(Word::Covered)).asked.len(), 1);
    }
}

#[test]
fn as_it_is_never_lasts_for_what_does_not_stay() {
    let lab = Lab::new();
    let from = talk("talk 1");
    let first = lab.one("a", &from, &lasting(Word::AsIs));
    assert!(!first.asked[0].lasts);
    let next = lab.one("b", &from, &says(Word::Covered));
    assert_eq!((next.words, next.asked.len()), (vec![Word::Covered], 1));
}

#[test]
fn a_lasting_answer_holds_for_what_comes_next_from_that_place() {
    for word in [Word::Covered, Word::LeftOut, Word::AsIs] {
        let lab = Lab::new();
        let from = folder("notes");
        let first = lab.one("a", &from, &lasting(word));
        assert!(first.asked[0].lasts);
        let kept = lab.kept();
        assert_eq!((kept.len(), kept[0].word), (1, word));
        assert_eq!((kept[0].place.as_str(), &kept[0].about), ("notes", &None));

        let next = lab.one("b", &from, &says(Word::Covered));
        assert_eq!((next.words, next.asked.len()), (vec![word], 0));
    }
    let lab = Lab::new();
    let from = talk("talk 1");
    lab.one("a", &from, &lasting(Word::LeftOut));
    let next = lab.one("b", &from, &says(Word::Covered));
    assert_eq!((next.words, next.asked.len()), (vec![Word::LeftOut], 0));
    assert!(lab.kept().is_empty());
}

#[test]
fn a_second_read_waits_its_turn_and_takes_what_was_said_to_last() {
    for from in [folder("notes"), talk("talk 1")] {
        let lab = Lab::new();
        let began = Instant::now();
        let looks = AtomicUsize::new(0);
        let questions = AtomicUsize::new(0);
        let tell = || {
            if lab.passing.now().is_some() {
                questions.fetch_add(1, Ordering::SeqCst);
            }
        };
        let late = || began.elapsed() > LONG;
        std::thread::scope(|all| {
            let first = all.spawn(|| lab.door(Some("page"), &[thing("a")], &from, &tell, &late));
            until(|| lab.passing.now().is_some());
            let second = all.spawn(|| {
                let waits = || {
                    looks.fetch_add(1, Ordering::SeqCst);
                    began.elapsed() > LONG
                };
                lab.door(Some("page"), &[thing("b")], &from, &tell, &waits)
            });
            until(|| looks.load(Ordering::SeqCst) >= 2);
            let shown = lab.passing.now().unwrap();
            assert!(!second.is_finished());
            assert!(lab.passing.answer(&shown.ticket, Some(Word::LeftOut), true));
            assert_eq!(first.join().unwrap(), Ok(vec![Word::LeftOut]));
            assert_eq!(second.join().unwrap(), Ok(vec![Word::LeftOut]));
        });
        assert_eq!(questions.load(Ordering::SeqCst), 1);
    }
}

#[test]
fn only_the_first_answer_with_the_ticket_on_screen_counts() {
    let lab = Lab::new();
    let tell = || {
        let Some(shown) = lab.passing.now() else {
            return;
        };
        assert!(!lab.passing.answer("another", Some(Word::AsIs), false));
        assert!(
            lab.passing
                .answer(&shown.ticket, Some(Word::LeftOut), false)
        );
        assert!(!lab.passing.answer(&shown.ticket, Some(Word::AsIs), false));
        assert!(lab.passing.now().is_none());
    };
    let began = Instant::now();
    let late = || began.elapsed() > LONG;
    let done = lab.door(Some("page"), &[thing("a")], &folder("notes"), &tell, &late);
    assert_eq!(done, Ok(vec![Word::LeftOut]));
}

#[test]
fn only_what_nobody_said_anything_of_is_asked_and_the_words_keep_their_order() {
    let lab = Lab::new();
    let from = folder("notes");
    lab.one("b", &from, &says(Word::AsIs));
    lab.one("d", &from, &says(Word::LeftOut));

    let all = ["a", "b", "c", "d"].map(thing);
    let heard = lab.read(Some("page"), &all, &from, &says(Word::Covered));
    let titles: Vec<&str> = heard.asked[0]
        .things
        .iter()
        .map(|one| one.title.as_str())
        .collect();
    assert_eq!((heard.asked.len(), titles), (1, vec!["a", "c"]));
    assert_eq!(
        heard.words,
        [Word::Covered, Word::AsIs, Word::Covered, Word::LeftOut]
    );
}

fn mirrored(toward: Toward) -> Source {
    Source {
        toward,
        ..folder("notes")
    }
}

#[test]
fn what_is_said_in_a_review_is_kept_of_each_file_and_of_the_place_only_when_it_lasts() {
    for (toward, word) in [
        (Toward::In, Word::Covered),
        (Toward::In, Word::AsIs),
        (Toward::Out, Word::LeftOut),
        (Toward::Out, Word::AsIs),
        (Toward::Shaped, Word::LeftOut),
        (Toward::Shaped, Word::AsIs),
    ] {
        for lasts in [false, true] {
            let lab = Lab::new();
            let from = mirrored(toward);
            let all = [thing("a"), thing("b")];
            let (said, asked) = lab.review(true, &all, &from, &|_| (Some(word), lasts));
            assert_eq!((said, asked), (Ok(word), 1));

            let abouts: Vec<_> = lab.kept().into_iter().map(|one| one.about).collect();
            let mut expected = vec![Some("a".to_owned()), Some("b".to_owned())];
            expected.extend(lasts.then_some(None));
            assert_eq!(abouts, expected, "{toward:?} {word:?}");
        }
    }
}

#[test]
fn one_closed_in_a_review_moves_nothing_keeps_nothing_and_never_tires_it() {
    let lab = Lab::new();
    let from = mirrored(Toward::Out);
    for _ in 0..=NOES_IN_A_ROW {
        let (said, asked) = lab.review(true, &[thing("a")], &from, &|_| (None, true));
        assert_eq!((said, asked), (Ok(Word::LeftOut), 1));
    }
    assert!(lab.kept().is_empty());
    let read = lab.one("a", &folder("notes"), &says(Word::AsIs));
    assert_eq!((read.words, read.asked.len()), (vec![Word::AsIs], 1));
}

#[test]
fn only_what_is_offered_can_be_said() {
    let refused = |toward, passes, word| {
        let lab = Lab::new();
        let from = mirrored(toward);
        let (said, _) = lab.review(passes, &[thing("a")], &from, &|shown| {
            assert!(!lab.passing.answer(&shown.ticket, Some(word), true));
            (None, false)
        });
        assert_eq!(said, Ok(Word::LeftOut));
        assert!(lab.kept().is_empty());
    };
    refused(Toward::Out, true, Word::Covered);
    refused(Toward::In, false, Word::AsIs);
    for toward in [Toward::Marked, Toward::Showing, Toward::Shaped] {
        refused(toward, true, Word::Covered);
        refused(toward, false, Word::AsIs);
    }
}

#[test]
fn as_it_is_in_a_review_moves_nothing_when_somebody_new_could_read_it_by_the_answer() {
    for (what, more) in grown() {
        let lab = Lab::new();
        let from = mirrored(Toward::In);
        let (said, _) = lab.review(true, &[thing("a")], &from, &|_| {
            lab.now_read_by(Some(more.clone()));
            (Some(Word::AsIs), false)
        });
        assert_eq!(said, Ok(Word::LeftOut), "{what}");
        assert!(lab.kept().is_empty(), "{what}");
    }
}

#[test]
fn a_document_somebody_could_send_away_lets_a_file_stay_as_it_is_and_not_its_place() {
    let lab = Lab::new();
    lab.now_read_by(Some(sends()));
    let from = mirrored(Toward::In);
    let (said, _) = lab.review(true, &[thing("a")], &from, &|shown| {
        assert!(!shown.lasts);
        (Some(Word::AsIs), true)
    });
    assert_eq!(said, Ok(Word::AsIs));
    let abouts: Vec<_> = lab.kept().into_iter().map(|one| one.about).collect();
    assert_eq!(abouts, [Some("a".to_owned())]);
}

#[test]
fn each_place_is_shown_once_in_each_sense_with_how_many_files_were_said_apart() {
    let nobody = Readers::default();
    let one = |toward, about: Option<&str>, word| {
        let file = about.map(thing);
        Kept::of(&mirrored(toward), file.as_ref(), word, &nobody)
    };
    let shown = by_place(vec![
        one(Toward::Out, Some("a"), Word::AsIs),
        one(Toward::In, Some("a"), Word::AsIs),
        one(Toward::In, None, Word::Covered),
        one(Toward::In, Some("b"), Word::LeftOut),
    ]);
    let rows: Vec<_> = shown
        .iter()
        .map(|row| (row.toward, row.word, row.files))
        .collect();
    assert_eq!(
        rows,
        [(Toward::In, Some(Word::Covered), 2), (Toward::Out, None, 1)]
    );
    assert_eq!(
        (shown[0].place.as_str(), shown[0].title.as_str()),
        ("notes", "notes")
    );
}

#[test]
fn another_key_in_a_file_is_asked_about_though_the_ones_before_may_stay_as_they_are() {
    let lab = Lab::new();
    let from = mirrored(Toward::In);
    let holds = |keys: &[&str]| Holding {
        keys: keys.iter().map(|one| (*one).to_owned()).collect(),
        ..thing("a")
    };
    let of = |keys: &[&str]| {
        let now = Readers::default();
        let by = (&now, from.toward.offers(true));
        kept::said(
            lab.private.path(),
            "home-board",
            &from,
            Some(&holds(keys)),
            by,
        )
    };
    let says = |keys: &[&str]| {
        let answer = |_: &Shown| (Some(Word::AsIs), false);
        lab.review(true, &[holds(keys)], &from, &answer).0.unwrap()
    };
    says(&["one", "two"]);
    assert_eq!(of(&["one", "two"]), Some(Word::AsIs));
    assert_eq!(of(&["one"]), Some(Word::AsIs));
    assert_eq!(of(&["one", "three"]), None);
    assert_eq!(of(&["one"]), None);

    says(&["one"]);
    assert_eq!(of(&[]), None);
    says(&[]);
    assert!(lab.kept().is_empty());
}

#[test]
fn a_review_says_nothing_of_what_it_did_not_list_unless_it_is_of_the_whole_place() {
    let all: Vec<Holding> = (0..THINGS_SHOWN + 2)
        .map(|nth| thing(&nth.to_string()))
        .collect();
    for lasts in [false, true] {
        let lab = Lab::new();
        let from = mirrored(Toward::In);
        let (said, _) = lab.review_each(true, &all, &from, &|shown| {
            assert_eq!((shown.things.len(), shown.more), (THINGS_SHOWN, 2));
            (Some(Word::AsIs), lasts)
        });
        let rest = [Word::LeftOut, Word::AsIs][usize::from(lasts)];
        let said = said.unwrap();
        assert_eq!(said[..THINGS_SHOWN], vec![Word::AsIs; THINGS_SHOWN]);
        assert_eq!(said[THINGS_SHOWN..], [rest, rest]);
        let kept = lab.kept();
        let files = kept.iter().filter(|one| one.about.is_some()).count();
        assert_eq!(files, THINGS_SHOWN);
        assert_eq!(kept.len() > files, lasts);
    }
}

fn gives(lab: &Lab, uses: &[PlaceUse], at: &str) -> Result<Vec<Placed>, Refused> {
    let notes = Placed {
        id: "notes".to_owned(),
        title: "Notes".to_owned(),
        kind: PlaceKind::Folder,
        uses: uses.to_vec(),
        at: at.into(),
        real: at.into(),
        suggested: None,
        distro: None,
        endings: Vec::new(),
    };
    let kept = (lab.private.path(), &lab.passing);
    given(kept, &who().id, (vec![notes], None), || Ok(()))
}

fn take_back(lab: &Lab) {
    taken_away(lab.private.path(), &who().id, "notes").unwrap();
}

fn take_back_whole(lab: &Lab) {
    take_back(lab);
    let kept = (lab.private.path(), &lab.passing);
    assert!(unsaid_and_stopped(kept, &who().id, "notes", || Ok(())).is_ok());
}

fn asked_again(lab: &Lab, about: &str, from: &Source) -> bool {
    !lab.one(about, from, &says(Word::Covered)).asked.is_empty()
}

fn of_notes() -> Source {
    folder(&kept::source_of("notes"))
}

#[test]
fn a_folder_given_again_starts_with_nothing_said_about_its_passwords() {
    let lab = Lab::new();
    gives(&lab, &[PlaceUse::Read], "notes").unwrap();
    lab.one("a", &folder("another"), &lasting(Word::LeftOut));
    lab.one("a b", &of_notes(), &lasting(Word::AsIs));
    assert_eq!(lab.kept().len(), 2);
    take_back(&lab);

    gives(&lab, &[PlaceUse::Read], "notes").unwrap();
    let left: Vec<_> = lab.kept().into_iter().map(|one| one.place).collect();
    assert_eq!(left, ["another"]);
}

#[test]
fn a_folder_given_again_is_asked_about_again_on_the_same_page() {
    for back in [take_back as fn(&Lab), take_back_whole] {
        let lab = Lab::new();
        let (another, once) = (folder("another"), source("once", false));
        gives(&lab, &[PlaceUse::Read], "notes").unwrap();
        lab.one("a", &of_notes(), &says(Word::AsIs));
        lab.one("b", &another, &says(Word::LeftOut));
        lab.one("c", &once, &lasting(Word::LeftOut));
        back(&lab);
        gives(&lab, &[PlaceUse::Read], "notes").unwrap();
        assert!(!asked_again(&lab, "b", &another));
        assert!(!asked_again(&lab, "d", &once));
        assert!(asked_again(&lab, "a", &of_notes()));
    }
}

#[test]
fn what_was_said_for_this_time_ends_with_its_folder() {
    let lab = Lab::new();
    let once = source(&of_notes().place, false);
    lab.one("a", &once, &lasting(Word::LeftOut));
    assert!(!asked_again(&lab, "b", &once));
    take_back_whole(&lab);
    assert!(asked_again(&lab, "b", &once));
}

#[test]
fn an_answer_that_comes_once_its_folder_was_taken_back_is_not_kept() {
    for again in [false, true] {
        for (said, does) in [
            (Word::AsIs, Word::Covered),
            (Word::LeftOut, Word::LeftOut),
            (Word::Covered, Word::Covered),
        ] {
            let lab = Lab::new();
            gives(&lab, &[PlaceUse::Read], "notes").unwrap();
            let heed = lab.one("a", &of_notes(), &|_| {
                take_back_whole(&lab);
                if again {
                    gives(&lab, &[PlaceUse::Read], "notes").unwrap();
                }
                (said, true)
            });
            assert_eq!(heed.words, [does]);
            assert!(lab.kept().is_empty());
            assert!(asked_again(&lab, "a", &of_notes()));
        }
    }
}

#[test]
fn nobody_is_asked_about_a_folder_that_was_given_again_while_the_read_waited() {
    let lab = Lab::new();
    let from = of_notes();
    let began = Instant::now();
    let looks = AtomicUsize::new(0);
    let late = || began.elapsed() > LONG;
    gives(&lab, &[PlaceUse::Read], "notes").unwrap();
    std::thread::scope(|all| {
        let first = all.spawn(|| lab.door(Some("page"), &[thing("a")], &from, &|| (), &late));
        until(|| lab.passing.now().is_some());
        let second = all.spawn(|| {
            let waits = || {
                looks.fetch_add(1, Ordering::SeqCst);
                late()
            };
            lab.door(Some("page"), &[thing("b")], &from, &|| (), &waits)
        });
        until(|| looks.load(Ordering::SeqCst) >= 2);
        take_back_whole(&lab);
        gives(&lab, &[PlaceUse::Read], "notes").unwrap();
        let shown = lab.passing.now().unwrap();
        assert!(lab.passing.answer(&shown.ticket, Some(Word::AsIs), true));
        assert_eq!(first.join().unwrap(), Ok(vec![Word::Covered]));
        assert_eq!(second.join().unwrap(), Err(Refused::Changed));
    });
    let next = lab.one("b", &from, &lasting(Word::AsIs));
    assert_eq!((next.words, next.asked.len()), (vec![Word::AsIs], 1));
    assert_eq!(lab.kept().len(), 1);
}

#[test]
fn an_answer_about_a_folder_is_kept_though_another_one_was_taken_back_meanwhile() {
    let lab = Lab::new();
    let another = folder("another");
    lab.one("a", &another, &|_| {
        take_back_whole(&lab);
        (Word::AsIs, true)
    });
    assert_eq!(lab.kept().len(), 1);
    assert!(!asked_again(&lab, "a", &another));
}

#[test]
fn a_review_answered_once_its_folder_was_taken_back_keeps_nothing() {
    let lab = Lab::new();
    let (said, _) = lab.review(true, &[thing("a")], &of_notes(), &|_| {
        take_back_whole(&lab);
        (Some(Word::AsIs), true)
    });
    assert_eq!(said, Ok(Word::LeftOut));
    assert!(lab.kept().is_empty());
}

#[test]
fn another_folder_under_the_same_name_starts_with_nothing_said_about_its_passwords() {
    let lab = Lab::new();
    gives(&lab, &[PlaceUse::Read], "notes").unwrap();
    lab.one("a", &of_notes(), &lasting(Word::AsIs));
    gives(&lab, &[PlaceUse::Read], "elsewhere").unwrap();
    assert!(lab.kept().is_empty());
}

#[test]
fn a_folder_that_may_do_more_keeps_what_was_said_about_its_passwords() {
    let lab = Lab::new();
    gives(&lab, &[PlaceUse::Read], "notes").unwrap();
    lab.one("a", &of_notes(), &lasting(Word::AsIs));
    let now = gives(&lab, &[PlaceUse::Out], "notes").unwrap();
    assert_eq!(now[0].uses, [PlaceUse::Out, PlaceUse::Read]);
    assert_eq!(lab.kept().len(), 1);
}

#[test]
fn a_folder_is_not_given_when_what_was_said_about_its_passwords_cannot_be_cleared() {
    let lab = Lab::new();
    let paths = tisty_core::Paths::new("data", "config");
    let private = paths.private();
    let said = paths.plugin_passing();
    let said = lab.private.path().join(said.strip_prefix(private).unwrap());
    std::fs::create_dir_all(said.join(format!("{}.json", who().id))).unwrap();
    let refused = gives(&lab, &[PlaceUse::Read], "notes");
    assert_eq!(refused.unwrap_err(), Refused::Failed);
    let places = lasting_places(lab.private.path(), &who().id).unwrap();
    assert!(places.get("notes").is_none());
}

fn forgets_all(lab: &Lab, place: &str) {
    let of = (who().id, place);
    let gone = (lab.passing).let_go(lab.private.path(), (&of.0, of.1), None);
    gone.unwrap();
}

fn forgets(lab: &Lab, place: &str, toward: Toward) -> std::io::Result<()> {
    let of = (who().id, place);
    (lab.passing).let_go(lab.private.path(), (&of.0, of.1), Some(toward))
}

#[test]
fn what_the_person_forgets_is_asked_again_on_a_page_that_is_open() {
    for (word, lasts) in [
        (Word::AsIs, true),
        (Word::LeftOut, true),
        (Word::AsIs, false),
    ] {
        let lab = Lab::new();
        let (notes, another) = (folder("notes"), folder("another"));
        lab.one("a", &notes, &|_| (word, lasts));
        lab.one("b", &another, &|_| (word, lasts));
        forgets(&lab, "notes", Toward::Read).unwrap();
        assert!(asked_again(&lab, "a", &notes));
        assert!(!asked_again(&lab, "b", &another));
        assert_eq!(lab.kept().len(), usize::from(lasts));
    }
}

#[test]
fn only_what_was_said_in_that_sense_is_forgotten() {
    let lab = Lab::new();
    let (read, brought) = (folder("notes"), mirrored(Toward::In));
    let brought = Source {
        place: read.place.clone(),
        ..brought
    };
    lab.one("a", &read, &lasting(Word::AsIs));
    let (said, _) = lab.review(true, &[thing("b")], &brought, &|_| (Some(Word::AsIs), true));
    assert_eq!(said, Ok(Word::AsIs));
    let before = lab.kept().len();
    forgets(&lab, "notes", Toward::Out).unwrap();
    assert_eq!(lab.kept().len(), before);
    assert!(!asked_again(&lab, "a", &read));

    forgets(&lab, "notes", Toward::In).unwrap();
    assert_eq!(lab.kept().len(), 1);
    assert!(!asked_again(&lab, "a", &read));
}

#[test]
fn what_is_taken_back_with_its_folder_is_asked_again_in_every_sense() {
    for toward in [
        Toward::Read,
        Toward::In,
        Toward::Marked,
        Toward::Showing,
        Toward::Out,
        Toward::Shaped,
    ] {
        let lab = Lab::new();
        let from = mirrored(toward);
        let ask = || {
            let (_, asked) = lab.review_each(true, &[thing("a")], &from, &|_| {
                forgets_all(&lab, "notes");
                (Some(Word::AsIs), true)
            });
            asked
        };
        assert_eq!(ask(), 1);
        assert!(lab.kept().is_empty(), "{toward:?}");
    }
}

#[test]
fn an_answer_that_comes_once_the_person_forgot_that_place_is_not_kept() {
    for (toward, kept) in [(Toward::Read, false), (Toward::In, true)] {
        let lab = Lab::new();
        let notes = folder("notes");
        let heed = lab.one("a", &notes, &|_| {
            forgets(&lab, "notes", toward).unwrap();
            (Word::AsIs, true)
        });
        assert_eq!(heed.words, [[Word::Covered, Word::AsIs][usize::from(kept)]]);
        assert_eq!(lab.kept().len(), usize::from(kept));
        assert_eq!(asked_again(&lab, "a", &notes), !kept);
    }
}

#[test]
fn what_could_not_be_forgotten_on_disk_is_asked_again_all_the_same() {
    let lab = Lab::new();
    let (notes, another) = (folder("notes"), folder("another"));
    lab.one("a", &notes, &lasting(Word::LeftOut));
    lab.one("b", &another, &lasting(Word::LeftOut));
    let at = std::fs::read_dir(lab.private.path().join("addon-passing")).unwrap();
    let at = at.map(|one| one.unwrap().path()).next().unwrap();
    let written = std::fs::read(&at).unwrap();
    std::fs::remove_file(&at).unwrap();
    std::fs::create_dir(&at).unwrap();
    assert!(forgets(&lab, "notes", Toward::Read).is_err());
    assert!(asked_again(&lab, "a", &notes));

    std::fs::remove_dir(&at).unwrap();
    std::fs::write(&at, written).unwrap();
    let seen = |about: &str, from: &Source| {
        let nobody = Readers::default();
        let private = lab.private.path();
        (lab.passing).left_out(private, &who().id, (&thing(about), from), &nobody)
    };
    assert!(!seen("c", &notes));
    assert!(seen("c", &another));
    assert!(asked_again(&lab, "c", &notes));
    assert!(!asked_again(&lab, "c", &another));
    let left: Vec<_> = lab.kept().into_iter().map(|one| one.place).collect();
    assert_eq!(left, ["another"]);
}
