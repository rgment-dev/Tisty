use std::path::PathBuf;

use super::*;
use crate::mirror::{Finish, Form, Ways};

struct Room {
    dir: tempfile::TempDir,
    form: Form,
    ways: Ways,
}

fn room(out: bool, back: bool) -> Room {
    Room {
        dir: tempfile::tempdir().unwrap(),
        form: Form::default(),
        ways: Ways { out, back },
    }
}

impl Room {
    fn at(&self) -> PathBuf {
        self.dir.path().join("one.md")
    }

    fn thing(&self) -> Thing<'_> {
        Thing {
            from: "m/out",
            doc: "one",
            words: "# One\n\nmine\n",
            root: self.dir.path(),
            at: self.at(),
            form: &self.form,
            ways: self.ways,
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

    fn would(&self, keep: Side) -> Act {
        let (book, home) = (Book::fresh("dev_here"), self.dir.path().join("mirrors"));
        let things = [self.thing()];
        let seen = foresee(&home, &book, &things);
        would(&home, &book, &things, (0, &seen[0]), keep)
    }
}

#[test]
fn both_sides_are_whole_and_only_while_they_say_what_was_seen() {
    let room = room(true, true);
    std::fs::write(room.at(), "# One\r\n\r\ntheirs\r\n").unwrap();
    let (book, things) = (Book::fresh("dev_here"), [room.thing()]);
    let seen = foresee(room.dir.path(), &book, &things);
    assert_eq!(seen[0].act, Act::Wait(Why::Stranger));

    let both = sides(&book, &things[0], &seen[0]).unwrap();
    assert_eq!(both.here, b"# One\r\n\r\nmine\r\n");
    assert_eq!(both.there, b"# One\r\n\r\ntheirs\r\n");
    assert_eq!(both.brings.as_deref(), Some("# One\n\ntheirs\n"));

    std::fs::write(room.at(), "# One\n\nlater\n").unwrap();
    assert_eq!(sides(&book, &things[0], &seen[0]), None);
}

#[test]
fn a_side_is_kept_only_by_the_way_that_takes_it_there() {
    for (out, back) in [(true, true), (true, false), (false, true)] {
        let room = room(out, back);
        std::fs::write(room.at(), "# One\n\ntheirs\n").unwrap();
        let went = |open, act| if open { act } else { Act::Wait(Why::Stranger) };
        assert_eq!(room.would(Side::Doc), went(out, Act::Write));
        assert_eq!(room.would(Side::File), went(back, Act::Bring));
        assert_eq!(std::fs::read(room.at()).unwrap(), b"# One\n\ntheirs\n");
    }
}
