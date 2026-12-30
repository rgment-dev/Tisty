use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use super::readers::{Reader, Way};
use super::*;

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
    }
}

fn source(place: &str, stays: bool) -> Source {
    Source {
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
                let answer = || self.passing.answer(&shown.ticket, word, lasting);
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

    fn kept(&self) -> BTreeMap<String, Kept> {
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
        assert!(!lab.passing.answer(&ticket, Word::AsIs, false));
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
        assert_eq!(lab.kept()["notes"].word, word);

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
            assert!(lab.passing.answer(&shown.ticket, Word::LeftOut, true));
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
        assert!(!lab.passing.answer("another", Word::AsIs, false));
        assert!(lab.passing.answer(&shown.ticket, Word::LeftOut, false));
        assert!(!lab.passing.answer(&shown.ticket, Word::AsIs, false));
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
