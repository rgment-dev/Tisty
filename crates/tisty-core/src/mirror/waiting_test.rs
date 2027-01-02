use std::path::PathBuf;

use super::*;
use crate::mirror::keys::tests as keys;
use crate::mirror::{
    Act, Answer, Desk, Finish, Form, Kind, Piece, Side, Ways, foresee, round, sides, would,
    would_all,
};

const WORDS: &str = "# One\n\nmine\n";
const RUNS: &str = "# One\n\nNow: !`date`\n";
const BOTH: Ways = Ways {
    out: true,
    back: true,
};

struct Room {
    _dir: tempfile::TempDir,
    home: PathBuf,
    root: PathBuf,
    form: Form,
}

struct Brings(Option<String>);

impl Desk for Brings {
    fn bring(&mut self, _: &str, _: &str, words: &str) -> Result<(), Why> {
        self.0 = Some(words.to_owned());
        Ok(())
    }
}

fn room() -> (Room, Book) {
    let dir = tempfile::tempdir().unwrap();
    let (home, root) = (dir.path().join("mirrors"), dir.path().join("out"));
    std::fs::create_dir(&root).unwrap();
    let room = Room {
        _dir: dir,
        home,
        root,
        form: Form::default(),
    };
    (room, Book::fresh("dev_here"))
}

impl Room {
    fn thing<'a>(&'a self, words: &'a str) -> Thing<'a> {
        Thing {
            from: "m/out",
            doc: "one",
            words,
            root: &self.root,
            at: self.at(),
            form: &self.form,
            ways: BOTH,
            short: Ways::default(),
            asks: Ways::default(),
            others: false,
            elsewhere: false,
            first: false,
            paused: false,
            partly: false,
            keys: None,
            calling: None,
            born: Finish::default(),
            comes: None,
            shaped: None,
            plain: false,
            part: None,
        }
    }

    fn at(&self) -> PathBuf {
        self.root.join("one.md")
    }

    fn says(&self) -> String {
        std::fs::read_to_string(self.at()).unwrap()
    }

    fn seen(&self, book: &Book, one: &Thing) -> Foreseen {
        foresee(&self.home, book, std::slice::from_ref(one)).remove(0)
    }

    fn goes(&self, book: &mut Book, one: &Thing) -> (Act, Option<String>) {
        book.keep(&self.home).unwrap();
        let mut desk = Brings(None);
        let told = round(&self.home, book, std::slice::from_ref(one), &mut desk);
        (told[0].act, desk.0)
    }

    /// The person's yes to what they were shown, and the round after it.
    fn agrees(&self, book: &mut Book, one: &Thing, keep: Side) -> (Act, Option<String>) {
        let seen = self.seen(book, one);
        let answer = Answer {
            keep,
            here: seen.here.unwrap(),
            there: seen.there,
            anew: false,
        };
        book.answer(one.spot(), answer);
        self.goes(book, one)
    }
}

#[test]
fn each_reason_is_told_and_one_yes_lets_all_of_them_go() {
    type Set = fn(&mut Thing<'_>);
    let all: [(Set, &str, &[Why]); 6] = [
        (|one| one.others = true, WORDS, &[Why::Others]),
        (|one| one.elsewhere = true, WORDS, &[Why::Elsewhere]),
        (|one| one.first = true, WORDS, &[Why::First]),
        (|_| (), RUNS, &[Why::Runs]),
        (|one| one.asks.out = true, WORDS, &[Why::Asks]),
        (
            |one| {
                (one.others, one.elsewhere, one.first) = (true, true, true);
                one.asks.out = true;
            },
            RUNS,
            &[
                Why::Others,
                Why::Elsewhere,
                Why::First,
                Why::Runs,
                Why::Asks,
            ],
        ),
    ];
    for (set, words, whys) in all {
        let (room, mut book) = room();
        let mut one = room.thing(words);
        set(&mut one);
        let seen = room.seen(&book, &one);
        assert_eq!(seen.act, Act::Wait(whys[0]));
        assert!(waits(&seen));
        let told = waiting(&book, &one, &seen).unwrap();
        assert_eq!((told.keep, told.was.as_deref()), (Side::Doc, None));
        assert_eq!(seen.keeps, Some(Side::Doc));
        assert_eq!(told.will, words.as_bytes());
        assert_eq!(told.whys, whys);
        assert_eq!(told.runs.is_empty(), !whys.contains(&Why::Runs));

        assert_eq!(room.goes(&mut book, &one).0, Act::Wait(whys[0]));
        assert!(!room.at().exists());
        assert_eq!(room.agrees(&mut book, &one, Side::Doc).0, Act::Write);
        assert_eq!(room.says(), words);
    }
}

#[test]
fn a_file_taken_away_is_written_again_with_a_yes_that_tells_all_else_it_lets_go() {
    let (room, mut book) = room();
    let one = room.thing(RUNS);
    assert_eq!(room.agrees(&mut book, &one, Side::Doc).0, Act::Write);
    std::fs::remove_file(room.at()).unwrap();
    let mut one = room.thing(RUNS);
    one.others = true;
    let seen = room.seen(&book, &one);
    assert_eq!((seen.act, waits(&seen)), (Act::Wait(Why::Gone), true));
    let told = waiting(&book, &one, &seen).unwrap();
    assert_eq!((told.keep, &told.was), (Side::Doc, &None));
    assert_eq!(told.whys, [Why::Gone, Why::Others, Why::Runs]);
    assert_eq!(room.agrees(&mut book, &one, Side::Doc).0, Act::Write);
    assert_eq!(room.says(), RUNS);
}

#[test]
fn a_file_taken_away_from_what_goes_out_no_more_asks_nothing() {
    let (room, mut book) = room();
    assert_eq!(room.goes(&mut book, &room.thing(WORDS)).0, Act::Write);
    std::fs::remove_file(room.at()).unwrap();
    let mut one = room.thing(WORDS);
    one.ways.out = false;
    let seen = room.seen(&book, &one);
    assert_eq!((seen.act, waits(&seen)), (Act::Wait(Why::Gone), false));
}

#[test]
fn a_first_time_over_a_file_that_says_the_same_only_takes_note_of_it() {
    let (room, mut book) = room();
    std::fs::write(room.at(), WORDS).unwrap();
    let one = Thing {
        first: true,
        ..room.thing(WORDS)
    };
    let seen = room.seen(&book, &one);
    assert_eq!(seen.act, Act::Wait(Why::First));
    let told = waiting(&book, &one, &seen).unwrap();
    assert_eq!(told.was.as_deref(), Some(WORDS.as_bytes()));
    assert_eq!(told.will, WORDS.as_bytes());
    let things = [one];
    let would = would(&room.home, &book, &things, (0, &seen), Side::Doc);
    assert_eq!(would, Act::Note);
    assert_eq!(room.agrees(&mut book, &things[0], Side::Doc).0, Act::Note);
}

#[test]
fn what_comes_in_is_the_yes_of_the_file_and_never_goes_over_it() {
    let (room, mut book) = room();
    assert_eq!(room.goes(&mut book, &room.thing(WORDS)).0, Act::Write);
    std::fs::write(room.at(), "# One\r\n\r\ntheirs\r\n").unwrap();
    let one = Thing {
        asks: BOTH,
        ..room.thing(WORDS)
    };
    let seen = room.seen(&book, &one);
    assert_eq!(seen.act, Act::Wait(Why::Asks));
    let told = waiting(&book, &one, &seen).unwrap();
    assert_eq!((told.keep, &told.whys[..]), (Side::File, &[Why::Asks][..]));
    assert_eq!(seen.keeps, Some(Side::File));
    assert_eq!(told.was.as_deref(), Some(WORDS.as_bytes()));
    assert_eq!(told.will, b"# One\n\ntheirs\n");

    let (act, brought) = room.agrees(&mut book, &one, Side::File);
    assert_eq!(act, Act::Bring);
    assert_eq!(brought.as_deref(), Some("# One\n\ntheirs\n"));
    assert_eq!(room.says(), "# One\r\n\r\ntheirs\r\n");
}

#[test]
fn it_is_told_only_as_it_was_seen_and_a_yes_to_it_is_to_no_other_words() {
    let (room, mut book) = room();
    let asks = |words| Thing {
        asks: BOTH,
        ..room.thing(words)
    };
    let (one, later) = (asks(WORDS), asks("# One\n\nlater\n"));
    let seen = room.seen(&book, &one);
    assert_eq!(waiting(&book, &later, &seen), None);
    std::fs::write(room.at(), "theirs\n").unwrap();
    assert_eq!(waiting(&book, &one, &seen), None);
    std::fs::remove_file(room.at()).unwrap();

    let answer = Answer {
        keep: Side::Doc,
        here: seen.here.unwrap(),
        there: seen.there,
        anew: false,
    };
    book.answer(one.spot(), answer);
    assert_eq!(room.goes(&mut book, &later).0, Act::Wait(Why::Asks));
    assert!(!room.at().exists());
    assert_eq!(room.goes(&mut book, &one).0, Act::Write);
    assert_eq!(room.goes(&mut book, &later).0, Act::Wait(Why::Asks));
}

#[test]
fn what_would_not_be_written_even_with_a_yes_is_known_before_it_is_asked() {
    use crate::veiled::{Hides, Seal, veiled};
    let token = "API_TOKEN=ghp_FAKEsecretTOKEN1234567890abcdefgh\n";
    let covered = veiled(token, Hides::Known, &Seal::new([0; 32], "x")).text;
    let (room, mut book) = room();
    let one = Thing {
        others: true,
        ..room.thing(&covered)
    };
    let seen = room.seen(&book, &one);
    assert_eq!(seen.act, Act::Wait(Why::Others));
    let things = [one];
    let told = would_all(&room.home, &book, &things, &[(0, &seen, Side::Doc)]);
    assert_eq!(told, [Act::Wait(Why::Covered)]);
    let act = room.agrees(&mut book, &things[0], Side::Doc).0;
    assert_eq!(act, Act::Wait(Why::Covered));
}

#[test]
fn a_piece_is_shown_in_its_whole_file_with_only_the_lines_it_would_have_run() {
    let was = "# Rules\n\nMine: !`whoami`\n";
    let piece = Piece {
        kind: Kind::Line,
        at: "Now".into(),
    };
    for (words, runs, whys) in [
        ("Now: !`date`", &[3][..], vec![Why::Others, Why::Runs]),
        ("Now: words", &[], vec![Why::Others]),
    ] {
        let (room, mut book) = room();
        std::fs::write(room.at(), was).unwrap();
        let one = Thing {
            others: true,
            part: Some(&piece),
            ways: Ways {
                back: false,
                ..BOTH
            },
            ..room.thing(words)
        };
        let seen = room.seen(&book, &one);
        assert_eq!(seen.act, Act::Wait(Why::Others));
        let told = waiting(&book, &one, &seen).unwrap();
        assert_eq!(told.was.as_deref(), Some(was.as_bytes()));
        assert_eq!(told.will, format!("{was}{words}\n").as_bytes());
        let lines: Vec<usize> = told.runs.into_iter().flatten().collect();
        assert_eq!((&*lines, told.whys), (runs, whys));

        assert_eq!(room.agrees(&mut book, &one, Side::Doc).0, Act::Write);
        assert_eq!(room.says(), format!("{was}{words}\n"));
    }
}

#[test]
fn what_only_comes_in_is_shown_as_it_would_and_an_empty_one_takes_a_yes() {
    let (room, mut book) = room();
    let seal = crate::veiled::Seal::new([7; 32], "here");
    let key = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
    let holds = |bytes: &[u8]| {
        std::fs::write(room.at(), bytes).unwrap();
        let file = std::fs::File::options().write(true).open(room.at());
        let ago = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
        file.unwrap().set_modified(ago).unwrap();
    };
    let one = |asks| Thing {
        ways: Ways {
            out: false,
            back: true,
        },
        asks,
        comes: Some(crate::mirror::Comes {
            seal: &seal,
            new: false,
            alike: false,
            goes_back: None,
        }),
        ..room.thing(WORDS)
    };
    holds(WORDS.as_bytes());
    assert_eq!(room.goes(&mut book, &one(Ways::default())).0, Act::Note);

    holds(format!("# One\n\ntoken = {key}\n").as_bytes());
    let says = [Why::Keys, Why::Secret].map(|why| keys::Brings(Err(why)));
    for unsaid in [None, Some(&says[0]), Some(&says[1])] {
        let asked = Thing {
            keys: unsaid.map(|one| one as &dyn crate::mirror::Keys),
            ..one(BOTH)
        };
        let seen = room.seen(&book, &asked);
        assert_eq!(seen.act, Act::Wait(Why::Asks));
        let told = waiting(&book, &asked, &seen).unwrap();
        assert_eq!((told.keep, &told.whys[..]), (Side::File, &[Why::Asks][..]));
        let will = String::from_utf8(told.will).unwrap();
        assert!(
            will.starts_with("# One\n\ntoken = ") && !will.contains(&key),
            "{will}"
        );
        let both = sides(&book, &asked, &seen).unwrap();
        assert_eq!(both.brings, Some(will));
    }

    holds(keys::IN_A_LINK.as_bytes());
    for says in [None, Some(Err(Why::Secret))].map(keys::Whole) {
        let asked = Thing {
            keys: Some(&says),
            ..one(BOTH)
        };
        let seen = room.seen(&book, &asked);
        assert_eq!(seen.act, Act::Wait(Why::Asks));
        let both = sides(&book, &asked, &seen).unwrap();
        assert_eq!(both.brings.as_deref(), Some(keys::IN_A_LINK));
        let things = [asked];
        let then = would(&room.home, &book, &things, (0, &seen), Side::File);
        let why = says.0.map_or(Why::Showing, |_| Why::Secret);
        assert_eq!(then, Act::Wait(why), "and then it is asked about");
    }

    let free = [one(Ways::default())];
    for nothing in [&b"\n"[..], &[0xff, 0xfe, b'\n', 0]] {
        holds(nothing);
        let seen = room.seen(&book, &free[0]);
        assert_eq!(seen.act, Act::Wait(Why::Emptied));
        let both = crate::mirror::sides(&book, &free[0], &seen).unwrap();
        assert_eq!(both.brings.as_deref().map(str::trim), Some(""));
        let would = |keep| would(&room.home, &book, &free, (0, &seen), keep);
        assert_eq!(would(Side::File), Act::Bring);
        assert!(matches!(would(Side::Doc), Act::Wait(_)), "nothing goes out");
    }
}

#[test]
fn a_file_with_a_password_is_shown_as_it_would_come() {
    let (room, mut book) = room();
    let says = keys::Brings(Ok(false));
    let mut one = room.thing(WORDS);
    one.asks.back = true;
    one.keys = Some(&says);
    assert_eq!(room.goes(&mut book, &one).0, Act::Write);
    let token = concat!("ghp_", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
    let words = format!("# One\n\ntoken = {token}\n");
    std::fs::write(room.at(), words).unwrap();
    let seen = room.seen(&book, &one);
    let will = waiting(&book, &one, &seen).unwrap().will;
    let brings = sides(&book, &one, &seen).unwrap().brings.unwrap();
    assert!(!brings.contains("ghp_"), "{brings}");
    assert_eq!(will, brings.as_bytes());
    let (act, came) = room.agrees(&mut book, &one, Side::File);
    assert_eq!((act, came), (Act::Bring, Some(brings)));
}
