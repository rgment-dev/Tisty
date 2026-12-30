use std::collections::BTreeMap;

use super::*;
use crate::linked::tests::linked_folder;
use crate::mirror::{Answer, Endings, Side};

const BOTH: Ways = Ways {
    out: true,
    back: true,
};
const OUT: Ways = Ways {
    out: true,
    back: false,
};
const BACK: Ways = Ways {
    out: false,
    back: true,
};

struct Room {
    _dir: tempfile::TempDir,
    home: PathBuf,
    root: PathBuf,
    docs: BTreeMap<String, String>,
    ways: Ways,
    others: bool,
    /// Those that wait for the person, and those they paused.
    waits: BTreeSet<&'static str>,
    paused: BTreeSet<&'static str>,
    first: bool,
    plain: bool,
    form: Form,
}

struct Docs<'a>(&'a mut BTreeMap<String, String>);

impl Desk for Docs<'_> {
    fn bring(&mut self, doc: &str, was: &str, words: &str) -> Result<(), Why> {
        if crate::agents::claimed(words) {
            return Err(Why::Barred);
        }
        let held = self.0.get_mut(doc).filter(|now| *now == was);
        held.map(|now| *now = words.to_owned()).ok_or(Why::Moving)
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
        docs: BTreeMap::new(),
        ways,
        others: false,
        waits: BTreeSet::new(),
        paused: BTreeSet::new(),
        first: false,
        plain: false,
        form: Form::default(),
    }
}

impl Room {
    fn doc(&mut self, name: &str, words: &str) {
        self.docs.insert(name.to_owned(), words.to_owned());
    }

    fn file(&self, name: &str, words: &str) {
        std::fs::write(self.root.join(name), words).unwrap();
    }

    fn says(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.root.join(name)).ok()
    }

    // Each document goes to the file of its name; `a+b` goes where `a` does.
    fn round(&mut self) -> Vec<Act> {
        let was = self.docs.clone();
        let things: Vec<Thing> = was
            .iter()
            .map(|(doc, words)| Thing {
                from: "m/out",
                doc,
                words,
                root: &self.root,
                at: self.root.join(doc.split('+').next().unwrap()),
                form: &self.form,
                ways: self.ways,
                asks: Ways::default(),
                elsewhere: false,
                first: self.first,
                born: Finish::default(),
                plain: self.plain,
                others: self.others || self.waits.contains(doc.as_str()),
                paused: self.paused.contains(doc.as_str()),
                partly: false,
            })
            .collect();
        let mut book = Book::open(&self.home, "dev_here").unwrap();
        let told = round(&self.home, &mut book, &things, &mut Docs(&mut self.docs));
        told.into_iter().map(|one| one.act).collect()
    }

    fn book(&self, told: impl FnOnce(&mut Book, &Path)) {
        let mut book = Book::open(&self.home, "dev_here").unwrap();
        told(&mut book, &self.root);
        book.keep(&self.home).unwrap();
    }
}

#[test]
fn out_alone_writes_the_document_and_never_brings_the_file() {
    let mut room = room(OUT);
    room.doc("a.md", "one\n");
    assert_eq!(room.round(), [Act::Write]);
    assert_eq!(room.round(), [Act::Rest]);
    room.doc("a.md", "two\n");
    assert_eq!(room.round(), [Act::Write]);
    assert_eq!(room.says("a.md").unwrap(), "two\n");
    room.file("a.md", "theirs\n");
    assert_eq!(room.round(), [Act::Wait(Why::OnlyOut)]);
    assert_eq!(
        (
            room.docs["a.md"].as_str(),
            room.says("a.md").unwrap().as_str()
        ),
        ("two\n", "theirs\n")
    );
}

#[test]
fn back_alone_brings_the_file_and_never_writes_it() {
    let mut room = room(BACK);
    room.doc("a.md", "one\n");
    assert_eq!(room.round(), [Act::Wait(Why::OnlyBack)]);
    assert_eq!(room.says("a.md"), None);
    room.file("a.md", "one\n");
    assert_eq!(room.round(), [Act::Note]);
    room.file("a.md", "two\n");
    assert_eq!(room.round(), [Act::Bring]);
    assert_eq!(room.docs["a.md"], "two\n");
    room.doc("a.md", "mine\n");
    assert_eq!(room.round(), [Act::Wait(Why::OnlyBack)]);
    assert_eq!(room.says("a.md").unwrap(), "two\n");
}

#[test]
fn both_ways_join_two_changes_and_a_clash_waits_whole() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n\ntwo\n\nthree\n");
    room.round();
    room.doc("a.md", "ONE\n\ntwo\n\nthree\n");
    room.file("a.md", "one\n\ntwo\n\nTHREE\n");
    assert_eq!(room.round(), [Act::Weave]);
    assert_eq!(room.docs["a.md"], "ONE\n\ntwo\n\nTHREE\n");
    assert_eq!(room.says("a.md").unwrap(), room.docs["a.md"]);
    assert_eq!(room.round(), [Act::Rest]);

    room.doc("a.md", "mine\n\ntwo\n\nTHREE\n");
    room.file("a.md", "theirs\n\ntwo\n\nTHREE\n");
    assert_eq!(room.round(), [Act::Wait(Why::Both)]);
    assert!(
        room.docs["a.md"].starts_with("mine") && room.says("a.md").unwrap().starts_with("theirs")
    );
}

#[test]
fn what_is_not_made_of_paragraphs_is_never_joined() {
    let mut room = room(BOTH);
    room.doc("a.csv", "1,2\n\n3,4\n");
    room.round();
    room.doc("a.csv", "9,2\n\n3,4\n");
    room.file("a.csv", "1,2\n\n3,9\n");
    assert_eq!(room.round(), [Act::Wait(Why::Both)]);
}

#[test]
fn a_file_that_was_there_is_adopted_if_it_says_the_same_and_waits_if_not() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\ntwo\n");
    room.doc("b.md", "mine\n");
    room.file("a.md", "\u{feff}one\r\ntwo");
    room.file("b.md", "theirs\n");
    assert_eq!(room.round(), [Act::Note, Act::Wait(Why::Stranger)]);
    assert_eq!(
        room.says("a.md").unwrap(),
        "\u{feff}one\r\ntwo",
        "adopted without a write"
    );
    room.doc("a.md", "one\n2\n");
    assert_eq!(room.round()[0], Act::Write);
    assert_eq!(
        room.says("a.md").unwrap(),
        "\u{feff}one\r\n2",
        "it keeps its own endings"
    );
}

#[test]
fn a_file_saved_with_other_endings_says_nothing_new_whatever_way_is_on() {
    for ways in [OUT, BACK, BOTH] {
        let mut room = room(ways);
        room.doc("a.md", "one\ntwo\n");
        room.file("a.md", "one\ntwo\n");
        room.round();
        room.file("a.md", "one\r\ntwo\r\n");
        assert_eq!(room.round(), [Act::Note]);
        assert_eq!(room.round(), [Act::Rest]);
        assert_eq!(room.docs["a.md"], "one\ntwo\n");
    }
}

#[test]
fn an_answer_is_to_the_words_that_were_seen() {
    let mut room = room(BOTH);
    room.doc("a.md", "mine\n");
    room.file("a.md", "theirs\n");
    room.round();
    let yes = |keep| Answer {
        keep,
        here: printed(b"mine\n"),
        there: Some(printed(b"theirs\n")),
    };
    room.book(|book, root| book.answer(&root.join("a.md"), yes(Side::Doc)));
    room.file("a.md", "newer\n");
    assert_eq!(room.round(), [Act::Wait(Why::Stranger)]);
    room.file("a.md", "theirs\n");
    assert_eq!(room.round(), [Act::Write]);
    assert_eq!(room.says("a.md").unwrap(), "mine\n");
    let kept = crate::linked::kept(&room.home, &room.root.join("a.md"));
    let last = crate::linked::read_kept(&room.home, &room.root.join("a.md"), kept[0].n);
    assert_eq!(last.unwrap(), b"theirs\n", "a copy of what it covered");
}

#[test]
fn others_words_do_not_go_out_and_a_joined_file_does_not_let_them() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n\ntwo\n");
    room.round();
    room.others = true;
    room.doc("a.md", "agent\n\ntwo\n");
    assert_eq!(room.round(), [Act::Wait(Why::Others)]);
    room.file("a.md", "one\n\n2\n");
    assert_eq!(room.round(), [Act::Wait(Why::Both)]);
    assert_eq!(room.says("a.md").unwrap(), "one\n\n2\n");
}

#[test]
fn a_file_gone_waits_and_a_whole_folder_gone_is_a_disk_away() {
    let mut room = room(BOTH);
    for name in ["a.md", "b.md"] {
        room.doc(name, "one\n");
    }
    room.round();
    std::fs::remove_file(room.root.join("a.md")).unwrap();
    assert_eq!(room.round(), [Act::Wait(Why::Gone), Act::Rest]);
    std::fs::remove_file(room.root.join("b.md")).unwrap();
    assert_eq!(room.round(), [Act::Wait(Why::NoPlace); 2]);
    let yes = Answer {
        keep: Side::Doc,
        here: printed(b"one\n"),
        there: None,
    };
    room.book(|book, root| book.answer(&root.join("a.md"), yes));
    assert_eq!(room.round(), [Act::Write, Act::Wait(Why::NoPlace)]);
    std::fs::remove_dir_all(&room.root).unwrap();
    assert_eq!(room.round(), [Act::Wait(Why::NoPlace); 2]);
    assert!(
        !room.root.exists(),
        "a folder that is away is never made again"
    );
}

#[test]
fn two_documents_for_one_file_wait_until_the_person_chooses() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.doc("a.md+2", "two\n");
    assert_eq!(room.round(), [Act::Wait(Why::Two); 2]);
    assert_eq!(room.says("a.md"), None);
    room.book(|book, root| book.choose(&root.join("a.md"), "a.md+2", ["a.md"]));
    assert_eq!(room.round(), [Act::Wait(Why::Two), Act::Write]);
    room.book(|book, root| book.choose(&root.join("a.md"), "a.md", ["a.md+2"]));
    assert_eq!(room.round(), [Act::Write, Act::Wait(Why::Two)]);
    assert_eq!(room.says("a.md").unwrap(), "one\n");
    room.file("a.md", "outside\n");
    room.book(|book, root| book.choose(&root.join("a.md"), "a.md+2", ["a.md"]));
    assert_eq!(
        room.round()[1],
        Act::Wait(Why::Stranger),
        "never joined with the words of another"
    );
}

#[test]
fn one_that_waits_or_is_paused_takes_the_file_from_nobody() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    assert_eq!(room.round(), [Act::Write]);
    let two = Act::Wait(Why::Two);
    room.doc("a.md+2", "two\n");
    room.waits.insert("a.md+2");
    room.doc("a.md", "one more\n");
    assert_eq!(room.round(), [Act::Write, two]);
    room.waits.clear();
    room.paused.insert("a.md+2");
    room.doc("a.md", "one again\n");
    assert_eq!(room.round(), [Act::Write, two]);
    room.paused.clear();
    assert_eq!(room.round(), [two, two], "now both would write");

    room.paused.insert("a.md");
    assert_eq!(room.round(), [two, two], "paused, it still holds its file");
    room.paused.clear();
    room.waits.insert("a.md");
    assert_eq!(room.round(), [two, two], "and so it does while it waits");
    assert_eq!(room.says("a.md").unwrap(), "one again\n");
}

#[test]
fn a_third_document_for_one_file_is_asked_again_once_it_would_write() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.doc("a.md+2", "two\n");
    room.book(|book, root| book.choose(&root.join("a.md"), "a.md", ["a.md", "a.md+2"]));
    let two = Act::Wait(Why::Two);
    assert_eq!(room.round(), [Act::Write, two]);
    room.doc("a.md+3", "three\n");
    room.waits.insert("a.md+3");
    assert_eq!(room.round(), [Act::Rest, two, two]);
    room.waits.clear();
    assert_eq!(room.round(), [two, two, two]);
    let all = ["a.md", "a.md+2", "a.md+3"];
    room.book(|book, root| book.choose(&root.join("a.md"), "a.md", all));
    assert_eq!(room.round(), [Act::Rest, two, two]);
}

#[test]
fn a_file_back_to_what_it_said_before_does_not_undo_the_document() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.round();
    room.doc("a.md", "two\n");
    room.round();
    room.file("a.md", "one\n");
    assert_eq!(room.round(), [Act::Wait(Why::Older)]);
    assert_eq!(room.docs["a.md"], "two\n");
    let yes = Answer {
        keep: Side::File,
        here: printed(b"two\n"),
        there: Some(printed(b"one\n")),
    };
    room.book(|book, root| book.answer(&root.join("a.md"), yes));
    assert_eq!(room.round(), [Act::Bring]);
    assert_eq!(room.docs["a.md"], "one\n");
}

#[test]
fn a_secret_or_what_is_no_text_never_comes_in() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.round();
    let key = format!(
        "-----BEGIN RSA PRIVATE KEY-----\n{}\n-----END RSA PRIVATE KEY-----\n",
        "a1B2".repeat(16)
    );
    room.file("a.md", &key);
    assert_eq!(room.round(), [Act::Wait(Why::Secret)]);
    std::fs::write(room.root.join("a.md"), [0xff, 0xfe, 0]).unwrap();
    assert_eq!(room.round(), [Act::Wait(Why::Unfit)]);
    assert_eq!(room.docs["a.md"], "one\n");
}

#[test]
fn a_book_lost_after_a_write_costs_nothing_and_one_for_a_restored_store_asks() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.round();
    std::fs::remove_file(room.home.join("book.json")).unwrap();
    assert_eq!(room.round(), [Act::Note]);
    room.doc("a.md", "older\n");
    room.book(|book, _| book.forget_bases());
    assert_eq!(room.round(), [Act::Wait(Why::Stranger)]);
    assert_eq!(room.says("a.md").unwrap(), "one\n");
}

#[test]
fn a_document_written_meanwhile_is_not_covered_by_what_comes_back() {
    struct Busy;
    impl Desk for Busy {
        fn bring(&mut self, _: &str, _: &str, _: &str) -> Result<(), Why> {
            Err(Why::Moving)
        }
    }
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.round();
    room.file("a.md", "two\n");
    let mut book = Book::open(&room.home, "dev_here").unwrap();
    let form = Form::default();
    let thing = Thing {
        from: "m/out",
        doc: "a.md",
        words: "one\n",
        root: &room.root,
        at: room.root.join("a.md"),
        form: &form,
        ways: BOTH,
        asks: Ways::default(),
        elsewhere: false,
        first: false,
        born: Finish::default(),
        plain: false,
        others: false,
        paused: false,
        partly: false,
    };
    let told = round(&room.home, &mut book, &[thing], &mut Busy);
    assert_eq!(told[0].act, Act::Wait(Why::Moving));
    assert_eq!(room.round(), [Act::Bring], "the next look brings it");
}

#[test]
fn only_the_words_a_form_names_go_out_and_the_rest_stays_in_the_document() {
    let mut room = room(BOTH);
    room.form = Form {
        part: crate::mirror::Part::Body,
        head: Some("# Kept\n".into()),
    };
    room.doc("a.md", "---\ntitle: One\n---\nwords\n");
    room.round();
    assert_eq!(room.says("a.md").unwrap(), "# Kept\nwords\n");
    room.file("a.md", "# Kept\r\nmore\r\n");
    assert_eq!(room.round(), [Act::Bring]);
    assert_eq!(room.docs["a.md"], "---\ntitle: One\n---\nmore\n");
    let book = Book::open(&room.home, "dev_here").unwrap();
    assert_eq!(
        book.row(&room.root.join("a.md")).unwrap().finish.endings,
        Endings::Crlf
    );
    assert_eq!(room.round(), [Act::Rest]);
}

#[test]
fn a_link_on_the_way_is_never_written_through() {
    let mut room = room(BOTH);
    room.doc("in/a.md", "one\n");
    let outside = room.home.with_file_name("elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    linked_folder(&room.root.join("in"), &outside);
    assert_eq!(room.round(), [Act::Wait(Why::Linked)]);
    assert_eq!(std::fs::read_dir(outside).unwrap().count(), 0);
}

#[test]
fn a_file_emptied_or_zeroed_by_a_cut_never_empties_its_document() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.round();
    for (now, why) in [
        ("", Why::Emptied),
        ("\n \n", Why::Emptied),
        ("\0\0\0\0", Why::Unfit),
    ] {
        room.file("a.md", now);
        assert_eq!(room.round(), [Act::Wait(why)], "{now:?}");
        assert_eq!(room.docs["a.md"], "one\n");
    }
    room.file("a.md", "");
    let yes = Answer {
        keep: Side::File,
        here: printed(b"one\n"),
        there: Some(printed(b"")),
    };
    room.book(|book, root| book.answer(&root.join("a.md"), yes));
    assert_eq!(room.round(), [Act::Bring], "unless the person says so");
    assert_eq!(room.docs["a.md"], "");
}

#[test]
fn a_file_that_would_make_the_document_another_kind_is_told_and_changes_nothing() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.round();
    room.file("a.md", "---\nagent: claude/rule/x.md\n---\none\n");
    assert_eq!(room.round(), [Act::Wait(Why::Barred)]);
    assert_eq!(room.docs["a.md"], "one\n");
}

#[test]
fn a_new_document_waits_where_the_only_file_there_was_is_gone() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.round();
    std::fs::remove_file(room.root.join("a.md")).unwrap();
    room.doc("b.md", "two\n");
    assert_eq!(
        room.round(),
        [Act::Wait(Why::Gone), Act::Wait(Why::NoPlace)]
    );
    assert_eq!(room.says("b.md"), None);
}

#[test]
fn a_file_the_disk_has_under_two_names_is_put_back_whichever_it_was() {
    let room = room(OUT);
    let (one, two) = (room.root.join("one.md"), room.root.join("two.txt"));
    std::fs::write(&one, "one\n").unwrap();
    std::fs::write(&two, "two\n").unwrap();
    let mut book = Book::fresh("dev_here");
    let print = printed(b"two\n");
    let row = Row {
        at: two.clone(),
        doc: "a".into(),
        from: "m/out".into(),
        said: print.clone(),
        file: print.clone(),
        before: None,
        words: print,
        finish: Finish::default(),
    };
    book.agree(&room.home, row, "two\n").unwrap();
    let took = take_away(&room.home, &mut book, &room.root, &two, &[&one, &two]);
    assert_eq!(took, Ok(true));
    assert_eq!(room.says("two.txt").unwrap(), "two\n");
    assert_eq!(room.says("one.md").unwrap(), "one\n");
}

#[test]
fn a_document_left_with_no_words_empties_no_file_and_makes_none() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.round();
    room.doc("a.md", " \n");
    room.doc("b.md", "\n");
    assert_eq!(room.round(), [Act::Wait(Why::Blank); 2]);
    assert_eq!(room.says("a.md").unwrap(), "one\n");
    assert_eq!(room.says("b.md"), None);
}

#[test]
fn a_plain_place_holds_one_kind_of_line_whatever_was_there() {
    let mut room = room(BOTH);
    room.plain = true;
    room.file("a.md", "\u{feff}one\r\n");
    room.doc("a.md", "one\n");
    room.others = true;
    assert_eq!(room.round(), [Act::Write], "the same words are no stranger");
    assert_eq!(room.says("a.md").unwrap(), "one\n");
    assert_eq!(room.round(), [Act::Rest]);
    for _ in 0..2 {
        room.file("a.md", "one\r\n");
        assert_eq!(room.round(), [Act::Write], "no new word, no question");
        assert_eq!(room.says("a.md").unwrap(), "one\n");
    }
    room.others = false;
    room.file("a.md", "two\r\n");
    assert_eq!(room.round(), [Act::Bring]);
    assert_eq!(room.docs["a.md"], "two\n");
    assert_eq!(room.says("a.md").unwrap(), "two\n");
    assert_eq!(room.round(), [Act::Rest]);
    room.file("b.md", "theirs\r\n");
    room.doc("b.md", "mine\n");
    assert_eq!(room.round(), [Act::Rest, Act::Wait(Why::Stranger)]);
}

#[test]
fn a_plain_place_with_only_the_way_back_is_never_written() {
    let mut room = room(BACK);
    room.plain = true;
    room.file("a.md", "one\r\n");
    room.doc("a.md", "one\n");
    assert_eq!(room.round(), [Act::Note]);
    room.file("a.md", "two\r\n");
    assert_eq!(room.round(), [Act::Bring]);
    assert_eq!(room.round(), [Act::Rest]);
    assert_eq!(room.says("a.md").unwrap(), "two\r\n");
}

#[test]
fn a_file_known_by_its_print_alone_goes_on_and_only_a_clash_asks() {
    let mut room = room(BOTH);
    room.file("a.md", "one\n");
    room.doc("a.md", "two\n");
    room.book(|book, root| {
        let print = printed(b"one\n");
        book.known(
            &root.join("a.md"),
            "a.md",
            "m/out",
            &print,
            Finish::default(),
        );
    });
    assert_eq!(room.round(), [Act::Write]);
    room.book(|book, root| {
        let print = printed(b"two\n");
        book.known(
            &root.join("a.md"),
            "a.md",
            "m/out",
            &print,
            Finish::default(),
        );
    });
    room.file("a.md", "two\n\nthree\n");
    room.doc("a.md", "zero\n\ntwo\n");
    assert_eq!(room.round(), [Act::Wait(Why::Both)]);
    room.doc("a.md", "two\n");
    assert_eq!(room.round(), [Act::Bring]);
}

#[test]
fn a_file_known_by_its_print_takes_its_words_at_the_first_look() {
    let mut room = room(BOTH);
    room.file("a.md", "one\n\ntwo\n");
    room.doc("a.md", "one\n\ntwo\n");
    room.book(|book, root| {
        let print = printed(b"one\n\ntwo\n");
        book.known(
            &root.join("a.md"),
            "a.md",
            "m/out",
            &print,
            Finish::default(),
        );
    });
    assert_eq!(room.round(), [Act::Rest]);
    room.file("a.md", "ONE\n\ntwo\n");
    room.doc("a.md", "one\n\nTWO\n");
    assert_eq!(room.round(), [Act::Weave]);
    assert_eq!(room.docs["a.md"], "ONE\n\nTWO\n");
}

#[test]
fn a_file_that_only_ends_its_lines_another_way_waits_its_first_time_too() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.file("a.md", "one\r\n");
    (room.plain, room.first) = (true, true);
    assert_eq!(room.round(), [Act::Wait(Why::Stranger)]);
    assert_eq!(room.says("a.md").unwrap(), "one\r\n");
    room.first = false;
    assert_eq!(room.round(), [Act::Write]);
    assert_eq!(room.says("a.md").unwrap(), "one\n");
}
