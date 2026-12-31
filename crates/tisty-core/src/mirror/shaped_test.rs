use std::path::{Path, PathBuf};

use super::*;
use crate::mirror::keys::tests::Says;
use crate::mirror::round::tests::same;
use crate::mirror::{Answer, Form, Keys, Stood, Ways, foresee, round};

const OUT: Ways = Ways {
    out: true,
    back: false,
};
const BACK: Ways = Ways {
    out: false,
    back: true,
};
const BOTH: Ways = Ways {
    out: true,
    back: true,
};

struct Room {
    _dir: tempfile::TempDir,
    home: PathBuf,
    root: PathBuf,
    name: &'static str,
    doc: String,
    ways: Ways,
    asks: Ways,
    first: bool,
    shaped: bool,
    /// What the plugin was asked for, by the side it was made from.
    asked: Vec<Side>,
    keys: Option<Result<(), Why>>,
}

struct Doc<'a>(&'a mut String);

impl Desk for Doc<'_> {
    fn bring(&mut self, _: &str, was: &str, words: &str) -> Result<(), Why> {
        if self.0 != was {
            return Err(Why::Moving);
        }
        words.clone_into(self.0);
        Ok(())
    }
}

/// The form a plugin knows: `[words]` in the file is `# words` in the document.
fn turned(from: Side, doc: &str, file: &[u8]) -> Result<Gives, Why> {
    match from {
        Side::Doc => {
            let words = doc.strip_prefix("# ").ok_or(Why::Unshaped)?;
            Ok(Gives::File(format!("[{}]", words.trim_end()).into_bytes()))
        }
        Side::File => {
            let text = std::str::from_utf8(file).map_err(|_| Why::Unshaped)?;
            let line = text.lines().next().unwrap_or_default();
            let words = line.strip_prefix('[').and_then(|one| one.strip_suffix(']'));
            Ok(Gives::Words(format!("# {}", words.ok_or(Why::Unshaped)?)))
        }
    }
}

fn room(ways: Ways) -> Room {
    let dir = tempfile::tempdir().unwrap();
    let (home, root) = (dir.path().join("mirrors"), dir.path().join("out"));
    std::fs::create_dir_all(&root).unwrap();
    Room {
        _dir: dir,
        home,
        root,
        name: "talk.jsonl",
        doc: "# one\n".into(),
        ways,
        asks: Ways::default(),
        first: false,
        shaped: true,
        asked: Vec::new(),
        keys: None,
    }
}

impl Room {
    fn at(&self) -> PathBuf {
        self.root.join(self.name)
    }

    fn file(&self, words: &str) {
        std::fs::write(self.at(), words).unwrap();
    }

    fn says(&self) -> String {
        std::fs::read_to_string(self.at()).unwrap_or_default()
    }

    fn with<T>(
        &mut self,
        does: impl FnOnce(&mut Self, &Path, &[Thing]) -> T,
        formed: Option<&Formed>,
    ) -> T {
        let (form, cut) = (Form::default(), Cut::Lines);
        let (root, words) = (self.root.clone(), self.doc.clone());
        let keys = self.keys.map(Says);
        let thing = Thing {
            from: "m/out",
            doc: "d",
            words: &words,
            root: &root,
            at: self.at(),
            form: &form,
            ways: self.ways,
            short: Ways::default(),
            asks: self.asks,
            others: false,
            elsewhere: false,
            first: self.first,
            paused: false,
            partly: false,
            keys: keys.as_ref().map(|one| one as &dyn Keys),
            born: Finish::default(),
            plain: false,
            part: None,
            comes: None,
            shaped: self.shaped.then_some(Shaped { cut: &cut, formed }),
        };
        let home = self.home.clone();
        does(self, &home, &[thing])
    }

    fn forms(&mut self) -> Option<Formed> {
        let file = std::fs::read(self.at()).unwrap_or_default();
        self.with(
            |room, home, things| {
                let book = Book::open(home, "dev_here").unwrap();
                let one = unformed(&book, things).pop()?;
                room.asked.push(one.from);
                Some(Formed {
                    gives: turned(one.from, one.thing.words, &file),
                    here: one.here,
                    there: one.there,
                })
            },
            None,
        )
    }

    fn goes(&mut self, formed: Option<&Formed>) -> Act {
        self.with(
            |room, home, things| {
                let mut book = Book::open(home, "dev_here").unwrap();
                let seen = foresee(home, &book, things);
                let told: Vec<Stood> = round(home, &mut book, things, &mut Doc(&mut room.doc));
                if formed.is_some() || !room.shaped {
                    same(&seen, &told);
                }
                told[0].act
            },
            formed,
        )
    }

    fn round(&mut self) -> Act {
        let formed = self.forms();
        self.goes(formed.as_ref())
    }

    fn answers(&self, keep: Side) {
        let mut book = Book::open(&self.home, "dev_here").unwrap();
        let said = Answer {
            keep,
            here: printed(self.doc.as_bytes()),
            there: Some(printed(self.says().as_bytes())),
            anew: false,
        };
        book.answer(&self.at(), said);
        book.keep(&self.home).unwrap();
    }
}

#[test]
fn a_document_with_a_password_waits_with_no_question_when_a_plugin_makes_its_file() {
    let mut room = room(OUT);
    room.doc = "# ghp_FAKEsecretTOKEN1234567890abcdefgh\n".into();
    for says in [None, Some(Err(Why::Keys)), Some(Ok(()))] {
        room.keys = says;
        assert_eq!(room.round(), Act::Wait(Why::Secret));
    }
    assert!(room.asked.is_empty(), "its plugin is asked for nothing");
}

#[test]
fn a_password_that_only_the_plugin_put_in_the_file_stays_out() {
    let mut room = room(OUT);
    room.keys = Some(Ok(()));
    let mut formed = room.forms().unwrap();
    formed.gives = Ok(Gives::File(
        b"[ghp_FAKEsecretTOKEN1234567890abcdefgh]".to_vec(),
    ));
    assert_eq!(room.goes(Some(&formed)), Act::Wait(Why::Secret));
    assert!(!room.at().exists());
}

#[test]
fn a_file_of_variables_a_plugin_makes_follows_its_document() {
    let mut room = room(OUT);
    room.name = "app.env";
    for doc in ["# PORT=3000\n", "# PORT=4000\n"] {
        room.doc = doc.into();
        assert_eq!(room.round(), Act::Write);
    }
}

#[test]
fn a_file_a_plugin_makes_is_not_written_over_while_it_holds_a_password_or_is_too_long_to_look_at() {
    let long = format!("[{}]", "a".repeat(crate::docs::READ_AT_MOST as usize));
    for (file, why) in [
        ("[ghp_FAKEsecretTOKEN1234567890abcdefgh]", Why::Secret),
        (long.as_str(), Why::TooBig),
    ] {
        let mut room = room(BOTH);
        assert_eq!(room.round(), Act::Write);
        room.file(file);
        room.doc = "# mine\n".into();
        assert_eq!(room.round(), Act::Wait(Why::Both));
        room.answers(Side::Doc);
        assert_eq!(room.round(), Act::Wait(why));
        assert!(room.says() == file);
    }
}

#[test]
fn each_side_becomes_what_the_plugin_made_of_the_other() {
    let mut room = room(BOTH);
    assert_eq!(room.round(), Act::Write);
    assert_eq!(room.says(), "[one]");
    room.asked.clear();
    assert_eq!(room.round(), Act::Rest);
    assert!(room.asked.is_empty(), "nothing moved, so nobody is asked");
    room.file("[two]");
    assert_eq!(room.round(), Act::Bring);
    assert_eq!(
        (room.doc.as_str(), room.says().as_str()),
        ("# two\n", "[two]")
    );
    assert_eq!(room.round(), Act::Rest);
    room.doc = "# three\n".into();
    assert_eq!(room.round(), Act::Write);
    assert_eq!(room.says(), "[three]");
    assert_eq!(room.asked, [Side::File, Side::Doc]);
}

#[test]
fn it_waits_for_what_was_not_turned_and_for_what_was_turned_before_it_moved() {
    let mut room = room(BOTH);
    assert_eq!(room.goes(None), Act::Wait(Why::Moving));
    assert!(!room.at().exists());
    let formed = room.forms().unwrap();
    room.doc = "# two\n".into();
    assert_eq!(room.goes(Some(&formed)), Act::Wait(Why::Moving));
    let formed = room.forms().unwrap();
    room.file("[theirs]");
    assert_eq!(room.goes(Some(&formed)), Act::Wait(Why::Stranger));
    assert_eq!(room.says(), "[theirs]");
}

#[test]
fn two_changes_are_never_joined_and_the_person_says_which_stays() {
    for (keep, act, doc, file) in [
        (Side::Doc, Act::Write, "# mine\n", "[mine]"),
        (Side::File, Act::Bring, "# theirs\n", "[theirs]"),
    ] {
        let mut room = room(BOTH);
        room.round();
        room.doc = "# mine\n".into();
        room.file("[theirs]");
        room.asked.clear();
        assert_eq!(room.round(), Act::Wait(Why::Both));
        assert!(room.asked.is_empty());
        room.answers(keep);
        assert_eq!(room.round(), act);
        assert_eq!((room.doc.as_str(), room.says().as_str()), (doc, file));
        assert_eq!(room.round(), Act::Rest);
    }
}

#[test]
fn one_way_alone_leaves_the_other_side_as_it_is() {
    let mut out = room(OUT);
    out.round();
    out.file("[theirs]");
    assert_eq!(out.round(), Act::Wait(Why::OnlyOut));
    assert_eq!(out.doc, "# one\n");
    let mut back = room(BACK);
    assert_eq!(back.round(), Act::Wait(Why::OnlyBack));
    back.file("[one]");
    assert_eq!(back.round(), Act::Note);
    back.file("[two]");
    assert_eq!(back.round(), Act::Bring);
    back.doc = "# mine\n".into();
    assert_eq!(back.round(), Act::Wait(Why::OnlyBack));
    assert_eq!(back.says(), "[two]");
}

#[test]
fn a_file_that_was_there_is_adopted_when_it_is_what_would_be_written() {
    for ways in [OUT, BACK, BOTH] {
        let mut room = room(ways);
        room.file("[one]");
        assert_eq!(room.round(), Act::Note);
        assert_eq!(room.round(), Act::Rest);
    }
    let mut room = room(BOTH);
    room.first = true;
    room.file("[one]");
    assert_eq!(room.round(), Act::Note);
    assert_eq!(room.round(), Act::Wait(Why::First), "it said no yes for it");
}

#[test]
fn what_has_no_form_waits_alone_and_empties_no_document() {
    let mut room = room(BOTH);
    room.round();
    room.file("no form");
    assert_eq!(room.round(), Act::Wait(Why::Unshaped));
    room.file("");
    assert_eq!(room.round(), Act::Wait(Why::Emptied));
    room.file("[two]");
    let mut formed = room.forms().unwrap();
    formed.gives = Ok(Gives::Words(String::new()));
    assert_eq!(room.goes(Some(&formed)), Act::Wait(Why::Emptied));
    formed.gives = Ok(Gives::File(b"[x]".to_vec()));
    assert_eq!(
        room.goes(Some(&formed)),
        Act::Wait(Why::Moving),
        "the other way"
    );
    assert_eq!(room.doc, "# one\n");
}

#[test]
fn a_long_file_comes_in_and_one_of_settings_that_long_does_not() {
    let long = format!("[two]\n{}\n", "x".repeat(READ_AT_MOST as usize));
    let mut talk = room(BACK);
    talk.file("[one]");
    talk.round();
    talk.file(&long);
    assert_eq!(talk.round(), Act::Bring);
    assert_eq!(talk.doc, "# two\n");
    assert_eq!(talk.round(), Act::Rest);
    let mut settings = room(BACK);
    settings.name = "talk.json";
    settings.file(&long);
    assert_eq!(settings.round(), Act::Wait(Why::TooBig));
    assert!(settings.asked.is_empty());
}

#[test]
fn what_connects_a_program_goes_neither_way_and_is_shown_to_no_plugin() {
    let mut there = room(BOTH);
    there.name = "talk.json";
    there.file(r#"{ "mcpServers": {} }"#);
    assert_eq!(there.round(), Act::Wait(Why::Connects));
    assert!(there.asked.is_empty());
    let mut named = room(OUT);
    named.name = "mcp.json";
    assert_eq!(named.round(), Act::Wait(Why::Connects));
    assert!(named.asked.is_empty());
    let mut made = room(OUT);
    made.name = "talk.json";
    let mut formed = made.forms().unwrap();
    formed.gives = Ok(Gives::File(br#"{ "mcpServers": {} }"#.to_vec()));
    assert_eq!(made.goes(Some(&formed)), Act::Wait(Why::Connects));
    assert!(!made.at().exists());
}

#[test]
fn what_a_program_would_run_is_never_written_for_a_plugin_that_made_it() {
    for (made, why) in [
        ("---\nhooks: x\n---\n", Why::Unshaped),
        ("Now: !`whoami`\n", Why::Unshaped),
        ("---\nmcpServers: x\n---\n", Why::Connects),
    ] {
        let mut room = room(OUT);
        room.name = "talk.md";
        let mut formed = room.forms().unwrap();
        formed.gives = Ok(Gives::File(made.into()));
        assert_eq!(room.goes(Some(&formed)), Act::Wait(why), "{made}");
        assert!(!room.at().exists());
    }
}

#[test]
fn a_file_that_asks_each_time_is_never_what_a_plugin_made_and_still_comes_in() {
    let mut room = room(BOTH);
    room.name = "talk.sh";
    let formed = room.forms().unwrap();
    room.asks = OUT;
    for first in [false, true] {
        room.first = first;
        assert_eq!(room.forms(), None);
        assert_eq!(room.goes(Some(&formed)), Act::Wait(Why::Unshaped));
        assert!(!room.at().exists());
    }

    room.first = false;
    room.file("[mine]\n");
    room.answers(Side::Doc);
    assert_eq!(room.round(), Act::Wait(Why::Unshaped));
    assert_eq!(room.says(), "[mine]\n");

    room.answers(Side::File);
    assert_eq!(room.round(), Act::Bring);
    assert_eq!(room.doc.trim_end(), "# mine");
    room.file("[more]\n");
    assert_eq!(room.round(), Act::Bring);
    room.doc = "# else\n".into();
    assert_eq!(room.round(), Act::Wait(Why::Unshaped));
    assert_eq!(room.says(), "[more]\n");
}

#[test]
fn a_mirror_that_begins_or_stops_being_turned_is_made_again() {
    for ways in [OUT, BOTH] {
        let mut room = room(ways);
        room.shaped = false;
        assert_eq!(room.round(), Act::Write);
        assert_eq!(room.says(), "# one\n");
        room.shaped = true;
        assert_eq!(room.round(), Act::Write);
        assert_eq!(room.says(), "[one]");
        room.shaped = false;
        assert_eq!(room.round(), Act::Write);
        assert_eq!(room.says(), "# one\n");
    }
    let mut room = room(BACK);
    room.file("[one]");
    room.round();
    room.shaped = false;
    assert_eq!(room.round(), Act::Bring);
    assert_eq!(room.doc, "[one]\n");
    room.shaped = true;
    assert_eq!(room.round(), Act::Bring);
    assert_eq!(room.doc, "# one\n");
}
