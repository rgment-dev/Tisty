use std::sync::atomic::{AtomicBool, Ordering};

use super::*;
use crate::linked::tests::linked_folder;
use crate::mirror::{Finish, Row};
use crate::pieces::{Against, Unfit};

const WAS: &str = "{\n  // mine\n  \"list\": [\n    \"a\",\n    \"mine\"\n  ]\n}\n";
const SAYS: &str = "\"mine\"";

fn all(home: &Path) -> Result<Vec<Result<Aside, Why>>, Why> {
    super::all(home, &|_| true)
}

fn one(home: &Path, id: &str) -> Result<Aside, Why> {
    super::one(home, id, &|_| true)
}

struct Room {
    base: tempfile::TempDir,
    root: tempfile::TempDir,
    at: PathBuf,
    whose: Whose,
    piece: Piece,
    book: Book,
}

fn room() -> Room {
    let base = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let at = root.path().join("s.json");
    std::fs::write(&at, WAS).unwrap();
    Room {
        base,
        root,
        at,
        whose: Whose {
            plugin: "one".to_owned(),
            loose: false,
        },
        piece: Piece {
            kind: Kind::Item,
            at: "list".to_owned(),
        },
        book: Book::fresh("dev_here"),
    }
}

impl Room {
    fn home(&self) -> PathBuf {
        self.base.path().join("aside")
    }

    fn backups(&self) -> PathBuf {
        self.base.path().join("backups")
    }

    fn from(&self) -> From<'_> {
        From {
            whose: &self.whose,
            place: "home",
            root: self.root.path(),
            at: &self.at,
            piece: &self.piece,
        }
    }

    fn asked(&self) -> Result<Asked, Why> {
        asked(&self.book, self.from(), SAYS, str::to_owned)
    }

    fn set(&self) -> Aside {
        let asked = self.asked().unwrap();
        set_aside(
            &self.home(),
            &self.backups(),
            self.from(),
            asked,
            Timestamp::UNIX_EPOCH,
        )
        .unwrap()
    }

    fn file(&self) -> String {
        std::fs::read_to_string(&self.at).unwrap()
    }

    fn write(&self, text: &str) {
        std::fs::write(&self.at, text).unwrap();
    }

    fn cut(&self) -> Aside {
        let mut one = self.set();
        one.out = false;
        keep(&self.home(), &one).unwrap();
        one
    }

    fn put_back(&self, one: &Aside, asked: &Asked) -> Result<(), Why> {
        put_back(&self.home(), &self.backups(), one, asked)
    }

    fn kept(&self) -> Vec<Result<Aside, Why>> {
        all(&self.home()).unwrap()
    }

    fn records(&self) -> usize {
        std::fs::read_dir(self.home()).map_or(0, |all| {
            all.flatten()
                .filter(|one| one.path().extension().is_some_and(|one| one == ENDING))
                .count()
        })
    }
}

#[test]
fn nothing_is_written_until_the_person_says_yes() {
    let room = room();
    let asked = room.asked().unwrap();
    assert_eq!((asked.said.as_str(), asked.there), (SAYS, true));
    assert!(!asked.now.contains(SAYS) && asked.now.contains("// mine"));
    assert_eq!(room.file(), WAS);
    assert!(!room.home().exists());
}

#[test]
fn a_piece_set_aside_is_kept_listed_and_put_back_to_the_byte() {
    let room = room();
    assert_eq!(all(&room.home()), Ok(Vec::new()));
    let kept = room.set();
    assert!(!room.file().contains(SAYS));
    assert_eq!(room.kept(), [Ok(kept.clone())]);
    assert_eq!(one(&room.home(), &kept.id), Ok(kept.clone()));
    assert_eq!((kept.said.as_str(), kept.place.as_str()), (SAYS, "home"));

    let asked = back(&room.book, &kept).unwrap();
    assert!(asked.there);
    assert!(!room.file().contains(SAYS), "asking writes nothing");
    room.put_back(&kept, &asked).unwrap();
    assert_eq!(room.file(), WAS);
    assert_eq!(room.kept(), []);
    assert_eq!(room.put_back(&kept, &asked), Err(Why::Missing));
    assert_eq!(room.file(), WAS);
}

#[test]
fn the_oldest_is_listed_first_and_one_thrown_away_is_gone() {
    let room = room();
    let first = room.set();
    std::thread::sleep(std::time::Duration::from_millis(5));
    room.write(WAS);
    let asked = asked(&room.book, room.from(), "\"a\"", str::to_owned).unwrap();
    let second = set_aside(
        &room.home(),
        &room.backups(),
        room.from(),
        asked,
        Timestamp::UNIX_EPOCH,
    )
    .unwrap();
    let ids: Vec<String> = room.kept().into_iter().map(|one| one.unwrap().id).collect();
    assert_eq!(ids, [first.id.clone(), second.id.clone()]);
    forget(&room.home(), &first.id).unwrap();
    forget(&room.home(), &first.id).unwrap();
    assert_eq!(one(&room.home(), &first.id), Err(Why::Missing));
    assert_eq!(room.kept(), [Ok(second)]);
}

#[test]
fn one_cut_before_its_file_was_written_is_forgotten() {
    let room = room();
    let kept = room.cut();
    room.write(WAS);
    assert_eq!(room.kept(), []);
    assert_eq!(room.records(), 0);
    assert_eq!(one(&room.home(), &kept.id), Err(Why::Missing));
    assert_eq!(room.file(), WAS);

    let again = room.cut();
    room.write(WAS);
    assert_eq!(one(&room.home(), &again.id), Err(Why::Missing));
    assert_eq!(room.records(), 0);
}

#[test]
fn one_cut_after_its_file_got_it_back_and_before_it_was_let_go_is_forgotten() {
    let room = room();
    let mut kept = room.set();
    let now = back(&room.book, &kept).unwrap().now;
    kept.out = false;
    keep(&room.home(), &kept).unwrap();
    room.write(&now);
    assert_eq!(room.kept(), []);
    assert_eq!(room.records(), 0);
}

#[test]
fn one_a_mirror_put_again_word_for_word_stays_aside_until_the_mirror_goes() {
    let mut room = room();
    let kept = room.set();
    let (text, left) = (room.piece)
        .put(&room.at, &room.file(), None, SAYS)
        .unwrap();
    assert_eq!(text, WAS);
    room.write(&text);
    let print = printed(left.said.as_bytes());
    let row = |left| Row {
        at: room.at.clone(),
        doc: "d".to_owned(),
        from: "m/p".to_owned(),
        said: print.clone(),
        file: print.clone(),
        before: Vec::new(),
        shaped: false,
        came: false,
        hid: 0,
        dropped: false,
        apart: false,
        words: String::new(),
        finish: Finish::default(),
        part: Some(crate::mirror::Parted {
            piece: room.piece.clone(),
            left,
        }),
    };
    let (made, noted) = (
        row(left.clone()),
        row(crate::pieces::Left {
            said: SAYS.to_owned(),
            made: None,
        }),
    );
    room.book.lay(made);
    assert_eq!(room.kept(), [Ok(kept.clone())]);
    assert_eq!(back(&room.book, &kept), Err(Why::Kept));
    let without = room.piece.take(&room.at, &room.file(), &left).unwrap();
    room.book.lay(noted);
    assert_eq!(back(&room.book, &kept), Err(Why::Already));
    room.book = Book::fresh("dev_here");
    room.write(&without);
    let asked = back(&room.book, &kept).unwrap();
    room.put_back(&kept, &asked).unwrap();
    assert_eq!((room.file(), room.records()), (WAS.to_owned(), 0));
}

#[test]
fn one_cut_after_it_went_back_somewhere_else_is_never_put_twice() {
    let room = room();
    let kept = room.set();
    room.write("{\"list\": [\"x\"]}");
    let asked = back(&room.book, &kept).unwrap();
    assert!(!asked.there);
    room.write(&asked.now);
    assert_eq!(room.kept(), [Ok(kept.clone())]);
    assert_eq!(back(&room.book, &kept), Err(Why::Already));
    assert_eq!(
        room.put_back(&kept, &asked),
        Err(Why::Fault(Fault::Changed))
    );
    assert_eq!(room.file(), asked.now);
    assert_eq!(room.records(), 1);
}

#[test]
fn a_file_changed_since_it_was_asked_leaves_no_record_and_no_change() {
    let room = room();
    let asked = room.asked().unwrap();
    let theirs = WAS.replace("\"a\"", "\"b\"");
    room.write(&theirs);
    let done = set_aside(
        &room.home(),
        &room.backups(),
        room.from(),
        asked,
        Timestamp::UNIX_EPOCH,
    );
    assert_eq!(done, Err(Why::Fault(Fault::Changed)));
    assert_eq!((room.file(), room.records()), (theirs, 0));
}

#[test]
fn a_file_changed_since_the_way_back_was_asked_keeps_the_record() {
    let room = room();
    let kept = room.set();
    let asked = back(&room.book, &kept).unwrap();
    let theirs = room.file().replace("\"a\"", "\"b\"");
    room.write(&theirs);
    assert_eq!(
        room.put_back(&kept, &asked),
        Err(Why::Fault(Fault::Changed))
    );
    assert_eq!((room.file(), room.records()), (theirs, 1));
}

#[test]
fn a_file_that_is_gone_is_made_anew_with_the_piece() {
    let room = room();
    let kept = room.set();
    std::fs::remove_file(&room.at).unwrap();
    assert_eq!(room.kept(), [Ok(kept.clone())]);
    let asked = back(&room.book, &kept).unwrap();
    assert!(!asked.there);
    room.put_back(&kept, &asked).unwrap();
    assert!(room.file().contains(SAYS), "{}", room.file());
    assert_eq!(room.records(), 0);
}

#[test]
fn a_piece_the_person_wrote_back_is_already_there() {
    let room = room();
    let kept = room.set();
    room.write(&WAS.replace("\"a\"", "\"b\""));
    assert_eq!(back(&room.book, &kept), Err(Why::Already));
    assert_eq!(room.records(), 1);
}

#[test]
fn a_name_is_no_way_to_another_folder() {
    let room = room();
    assert_eq!(one(&room.home(), "abc"), Err(Why::Missing));
    let kept = room.set();
    let said = serde_json::to_vec(&kept).unwrap();
    let beside = room.base.path().join("x.json");
    std::fs::write(&beside, said).unwrap();
    for id in ["../x", "..\\x", "", ".", "nothing", "a/b"] {
        assert_eq!(one(&room.home(), id), Err(Why::Missing), "{id:?}");
    }
    assert!(beside.exists());
}

#[test]
fn throwing_one_away_never_reaches_another_folder() {
    let room = room();
    room.set();
    let beside = room.base.path().join("x.json");
    std::fs::write(&beside, "theirs").unwrap();
    let done = forget(&room.home(), "../x");
    assert!(beside.exists(), "{done:?} took {}", beside.display());
}

#[test]
fn a_record_of_a_later_version_or_a_broken_one_is_unread_and_stays() {
    let room = room();
    let kept = room.set();
    let at = named(&room.home(), &kept.id).unwrap();
    let mut later = serde_json::to_value(&kept).unwrap();
    later["v"] = serde_json::Value::from(KEPT + 1);
    for said in [later.to_string(), "{".to_owned()] {
        std::fs::write(&at, &said).unwrap();
        room.write(WAS);
        assert_eq!(one(&room.home(), &kept.id), Err(Why::Unread));
        assert_eq!(room.kept(), [Err(Why::Unread)]);
        assert_eq!(std::fs::read_to_string(&at).unwrap(), said);
    }
    let asked = Asked {
        now: "{}".to_owned(),
        said: SAYS.to_owned(),
        there: true,
        was: WAS.to_owned(),
        seen: Some(printed(WAS.as_bytes())),
    };
    assert_eq!(room.put_back(&kept, &asked), Err(Why::Unread));
    assert_eq!(room.file(), WAS);
}

#[test]
fn a_piece_tisty_keeps_is_not_taken() {
    let mut room = room();
    let print = printed(WAS.as_bytes());
    let row = Row {
        from: String::new(),
        at: room.at.clone(),
        doc: "d".into(),
        said: print.clone(),
        file: print.clone(),
        before: Vec::new(),
        shaped: false,
        came: false,
        hid: 0,
        dropped: false,
        apart: false,
        words: print,
        finish: Finish::default(),
        part: None,
    };
    room.book.agree(&room.home(), row, WAS).unwrap();
    assert_eq!(room.asked(), Err(Why::Kept));
    assert_eq!(room.file(), WAS);
}

#[test]
fn a_folder_that_is_not_here_is_no_place_and_the_record_stays() {
    let room = room();
    let kept = room.set();
    let asked = back(&room.book, &kept).unwrap();
    std::fs::remove_dir_all(room.root.path()).unwrap();
    assert_eq!(room.asked(), Err(Why::NoPlace));
    assert_eq!(back(&room.book, &kept), Err(Why::NoPlace));
    assert_eq!(room.put_back(&kept, &asked), Err(Why::NoPlace));
    assert_eq!(room.kept(), [Ok(kept)]);
    assert!(!room.root.path().exists());
}

#[test]
fn a_linked_folder_is_refused() {
    let mut room = room();
    let elsewhere = tempfile::tempdir().unwrap();
    std::fs::write(elsewhere.path().join("s.json"), WAS).unwrap();
    let linked = room.root.path().join("linked");
    linked_folder(&linked, elsewhere.path());
    room.at = linked.join("s.json");
    assert_eq!(room.asked(), Err(Why::Fault(Fault::Linked)));
    let outside = std::fs::read_to_string(elsewhere.path().join("s.json")).unwrap();
    assert_eq!(outside, WAS);
}

#[test]
fn a_file_that_is_missing_away_or_not_text_is_not_asked_about() {
    let room = room();
    std::fs::write(&room.at, [0xff, 0xfe, 0x00]).unwrap();
    assert_eq!(room.asked(), Err(Why::NotText));
    room.write(WAS);
    std::fs::write(room.root.path().join(".s.json.icloud"), "").unwrap();
    assert_eq!(room.asked(), Err(Why::Away));
    std::fs::remove_file(&room.at).unwrap();
    std::fs::remove_file(room.root.path().join(".s.json.icloud")).unwrap();
    assert_eq!(room.asked(), Err(Why::Refused(Refused::Gone)));
}

#[test]
fn what_the_piece_refuses_is_said_as_it_is() {
    let room = room();
    room.write("{\"list\": [\"mine\", \"mine\"]}");
    assert_eq!(
        room.asked(),
        Err(Why::Refused(Refused::Against(Against::Repeated)))
    );
    room.write("{");
    assert_eq!(
        room.asked(),
        Err(Why::Refused(Refused::Unfit(Unfit::Unreadable)))
    );
}

#[test]
fn only_a_line_outside_a_txt_is_something_obeyed() {
    let piece = |kind| Piece {
        kind,
        at: "a".to_owned(),
    };
    for (file, kind, run) in [
        ("a.md", Kind::Line, false),
        ("a.txt", Kind::Line, true),
        ("a.TXT", Kind::Line, true),
        ("a.json", Kind::Item, true),
    ] {
        assert_eq!(runs(Path::new(file), &piece(kind)), run, "{file}");
    }
}

#[test]
fn listing_while_one_goes_out_never_loses_it() {
    let room = room();
    let home = room.home();
    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let listing = scope.spawn(|| {
            while !done.load(Ordering::Relaxed) {
                for one in all(&home).unwrap() {
                    one.unwrap();
                }
            }
        });
        let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            for round in 0..60 {
                let kept = room.set();
                assert_eq!(one(&home, &kept.id), Ok(kept.clone()), "round {round}");
                assert!(!room.file().contains(SAYS), "round {round}");
                let asked = back(&room.book, &kept).unwrap();
                room.put_back(&kept, &asked).unwrap();
                assert_eq!(room.file(), WAS, "round {round}");
            }
        }));
        done.store(true, Ordering::Relaxed);
        listing.join().unwrap();
        out.unwrap();
    });
}

#[test]
fn a_write_told_as_failed_that_landed_keeps_the_piece() {
    let room = room();
    let asked = room.asked().unwrap();
    room.write(&asked.now);
    let (home, backups) = (room.home(), room.backups());
    let kept = set_aside(&home, &backups, room.from(), asked, Timestamp::UNIX_EPOCH).unwrap();
    assert_eq!(room.kept(), [Ok(kept.clone())]);
    let asked = back(&room.book, &kept).unwrap();
    room.put_back(&kept, &asked).unwrap();
    assert_eq!(room.file(), WAS);
}

#[test]
fn a_line_a_mirror_put_is_not_set_aside_by_a_shorter_start() {
    let mut room = room();
    room.at = room.root.path().join("n.md");
    let put = Piece {
        kind: Kind::Line,
        at: "@rules.md".to_owned(),
    };
    let (text, left) = put
        .put(&room.at, "# mine\n", None, "@rules.md one")
        .unwrap();
    room.write(&text);
    let print = printed(left.said.as_bytes());
    room.book.lay(Row {
        at: room.at.clone(),
        doc: "d".to_owned(),
        from: "m/p".to_owned(),
        said: print.clone(),
        file: print,
        before: Vec::new(),
        shaped: false,
        came: false,
        hid: 0,
        dropped: false,
        apart: false,
        words: String::new(),
        finish: Finish::default(),
        part: Some(crate::mirror::Parted { piece: put, left }),
    });
    room.piece = Piece {
        kind: Kind::Line,
        at: "@".to_owned(),
    };
    let told = asked(&room.book, room.from(), "@rules.md one", str::to_owned);
    assert_eq!(told, Err(Why::Kept));
}
