use std::collections::BTreeMap;

use super::*;
use crate::linked::tests::linked_folder;
use crate::mirror::keys::any_seal;
use crate::mirror::keys::tests::{Brings, IN_A_LINK, Says, Whole};
use crate::mirror::{Answer, Endings, Halted, Pause, Side, Unread, let_go};
use crate::veiled::{Hides, veiled};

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
    /// What the person said of the passwords that would leave.
    keys: Option<Says>,
    /// What they said of those that would come.
    brings: Option<Brings>,
    whole: Option<Whole>,
}

struct Docs<'a>(&'a mut BTreeMap<String, String>);

impl Desk for Docs<'_> {
    fn named(&self, doc: &str) -> Option<String> {
        self.0.contains_key(doc).then(|| format!("the {doc}"))
    }

    fn bring(&mut self, doc: &str, was: &str, words: &str) -> Result<(), Why> {
        if crate::agents::claimed(words) {
            return Err(Why::Barred);
        }
        let held = self.0.get_mut(doc).filter(|now| *now == was);
        held.map(|now| *now = words.to_owned()).ok_or(Why::Moving)
    }
}

/// What was foreseen is what was done, but for what the document itself does not take.
pub(crate) fn same(seen: &[Foreseen], told: &[Stood]) {
    assert_eq!(seen.len(), told.len(), "{seen:?} against {told:?}");
    let one = |doc: &str, at: &Path, act: Act| (doc.to_owned(), at.to_owned(), act);
    let told = told.iter().zip(seen).map(|(told, seen)| match told.act {
        Act::Wait(Why::Barred) => one(&told.doc, &told.at, seen.act),
        act => one(&told.doc, &told.at, act),
    });
    let told: Vec<_> = told.collect();
    let seen: Vec<_> = seen
        .iter()
        .map(|seen| one(&seen.doc, &seen.at, seen.act))
        .collect();
    assert_eq!(seen, told);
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
        keys: None,
        brings: None,
        whole: None,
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

    fn lets_go(&self) -> Result<Vec<Stood>, Halted> {
        let all = Pause {
            mirror: "m".into(),
            doc: None,
            place: None,
        };
        let roots = BTreeMap::from([("m/out".to_owned(), self.root.clone())]);
        let_go(&self.home, "dev_here", &[(all, true)], &roots, &|_| Ok(()))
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
                shaped: None,
                plain: self.plain,
                others: self.others || self.waits.contains(doc.as_str()),
                paused: self.paused.contains(doc.as_str()),
                partly: false,
                keys: match (&self.brings, &self.whole) {
                    (_, Some(one)) => Some(one as &dyn Keys),
                    (Some(one), _) => Some(one as &dyn Keys),
                    _ => self.keys.as_ref().map(|one| one as &dyn Keys),
                },
                calling: None,
                short: Ways::default(),
                part: None,
                comes: None,
            })
            .collect();
        let mut book = Book::open(&self.home, "dev_here").unwrap();
        let seen = foresee(&self.home, &book, &things);
        let told = round(&self.home, &mut book, &things, &mut Docs(&mut self.docs));
        same(&seen, &told);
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
        anew: false,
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
    let yes = |anew| Answer {
        keep: Side::Doc,
        here: printed(b"one\n"),
        there: None,
        anew,
    };
    room.book(|book, root| book.answer(&root.join("a.md"), yes(false)));
    assert_eq!(
        room.round(),
        [Act::Wait(Why::NoPlace); 2],
        "said of one file"
    );
    room.book(|book, root| book.answer(&root.join("a.md"), yes(true)));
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
        anew: false,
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
fn a_whole_file_that_connects_a_program_to_an_agent_goes_neither_way() {
    const PLAIN: &str = "{\"theme\": \"dark\"}\n";
    for (name, plain, connects) in [
        ("mcp.json", PLAIN, PLAIN),
        (".mcp.json", PLAIN, PLAIN),
        ("settings.json", PLAIN, "{\"a\": 1, \"mcpServers\": {}}\n"),
        ("settings.json", PLAIN, "{\"\\u006dcpServers\": {}}\n"),
        ("settings.json", PLAIN, "{\"mcpServers\": {},,}\n"),
        ("settings", PLAIN, "{\"mcpServers\": {}}\n"),
        (
            "config.toml",
            "a = 1\n",
            "[mcp_servers.x]\ncommand = \"y\"\n",
        ),
        ("config.toml", "a = 1\n", "\"\\u006dcp\" = 1\n"),
        ("config.yaml", "a: 1\n", "mcpServers:\n  - name: x\n"),
        ("config.yaml", "a: 1\n", "\"\\x6dcpServers\": 1\n"),
        ("config.yaml", "a: 1\n", "? \"m\\\n   cpServers\"\n: x: 1\n"),
        ("settings.json5", PLAIN, "{\"m\\cpServers\": {}}\n"),
        ("settings.json5", PLAIN, "{'m\\\ncpServers': {}}\n"),
        ("settings.json5", PLAIN, "{'m\\\r\ncpServers': {}}\n"),
        ("settings.json", PLAIN, "{\"mc\\zpServers\": {}}\n"),
    ] {
        for ways in [OUT, BACK, BOTH] {
            for (doc, file) in [
                (connects, None),
                (connects, Some(plain)),
                (plain, Some(connects)),
                (connects, Some(connects)),
            ] {
                let mut room = room(ways);
                room.doc(name, doc);
                if let Some(file) = file {
                    room.file(name, file);
                }
                let said = format!("{name} {doc:?} {file:?} {ways:?}");
                assert_eq!(room.round(), [Act::Wait(Why::Connects)], "{said}");
                assert_eq!(room.says(name).as_deref(), file, "{said}");
                assert_eq!(room.docs[name], doc, "{said}");
            }
        }
    }
}

#[test]
fn settings_that_connect_nothing_and_words_about_it_go_as_any_other() {
    for (name, words) in [
        (
            "settings.json",
            "{\"beforeMCPExecution\": [], \"streamCpu\": 1}\n",
        ),
        ("config.toml", "model = \"mcp\"\n"),
        ("config.yaml", "home: C:\\Users\\one\n"),
        ("mcp.md", "# mcpServers\n"),
        ("run.sh", "echo one\n"),
        ("mcp_server.py", "MCP_PORT = 3000\nHOST = \"localhost\"\n"),
    ] {
        let mut room = room(OUT);
        room.doc(name, words);
        assert_eq!(room.round(), [Act::Write], "{name}");
        assert_eq!(room.says(name).as_deref(), Some(words), "{name}");
    }
}

#[test]
fn what_a_program_would_run_as_it_reads_a_file_waits_for_the_person_each_time() {
    for (head, doc) in [
        (Some("---\nname: x\n"), "hooks:\n  Stop: []\n---\nWords.\n"),
        (Some("---\n"), "a: 1\r\nhooks: x\r\n---\r\nWords.\r\n"),
        (Some("---\nabout: \"x\n"), "y\"\nhooks: x\n---\n"),
        (Some("+++\n"), "[hooks]\n+++\nWords.\n"),
        (None, "---\nhooks:\n  Stop: []\n---\nWords.\n"),
        (None, "\u{feff}---\r\nhooks: x\r\n---\r\nWords.\r\n"),
        (None, "---js\n{ a: 1 }\n---\n"),
        (None, "Now: !`whoami`\n"),
        (None, "```!\nwhoami\n```\n"),
    ] {
        for name in ["a.md", "a.mdc", "rules"] {
            let mut room = room(BOTH);
            room.form.head = head.map(str::to_owned);
            room.doc(name, doc);
            assert_eq!(
                room.round(),
                [Act::Wait(Why::Runs)],
                "{name} {head:?} {doc:?}"
            );
            assert_eq!(room.says(name), None);

            let whole = room.form.written(doc, Finish::default()).unwrap();
            let yes = Answer {
                keep: Side::Doc,
                here: printed(&whole),
                there: None,
                anew: false,
            };
            room.book(|book, root| book.answer(&root.join(name), yes));
            assert_eq!(room.round(), [Act::Write], "{name} {head:?} {doc:?}");
            assert_eq!(room.round(), [Act::Rest]);
            room.doc(name, &format!("{doc}More.\n"));
            assert_eq!(
                room.round(),
                [Act::Wait(Why::Runs)],
                "once is not each time"
            );
        }
    }
}

#[test]
fn a_header_that_would_connect_a_program_goes_neither_way() {
    let connects = "---\nmcpServers:\n  x: {}\n---\nWords.\n";
    for (doc, file) in [(connects, None), ("Words.\n", Some(connects))] {
        let mut room = room(BOTH);
        room.doc("a.md", doc);
        if let Some(file) = file {
            room.file("a.md", file);
        }
        assert_eq!(room.round(), [Act::Wait(Why::Connects)]);
        assert_eq!(
            (room.docs["a.md"].as_str(), room.says("a.md").as_deref()),
            (doc, file)
        );
    }
    let mut parted = room(OUT);
    parted.form.head = Some("---\nname: x\n".into());
    parted.doc("a.md", "mcpServers: {}\n---\nWords.\n");
    assert_eq!(parted.round(), [Act::Wait(Why::Connects)]);
    assert_eq!(parted.says("a.md"), None);
}

#[test]
fn two_changes_that_would_have_something_run_once_joined_are_not_joined() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n\ntwo\n\nthree\n");
    assert_eq!(room.round(), [Act::Write]);
    let (doc, file) = ("---\n\ntwo\n\nthree\n", "one\n\ntwo\n\nhooks: x\n");
    room.doc("a.md", doc);
    room.file("a.md", file);
    assert_eq!(room.round(), [Act::Wait(Why::Both)]);
    assert_eq!(
        (
            room.docs["a.md"].as_str(),
            room.says("a.md").unwrap().as_str()
        ),
        (doc, file)
    );
}

/// What each copy of a file says, from the first, with what it came from.
fn copies(home: &Path, at: &Path) -> Vec<(String, linked::Origin)> {
    let mut all: Vec<_> = linked::kept(home, at).iter().map(|one| one.n).collect();
    all.sort_unstable();
    let told = |n| {
        let copy = linked::read_kept(home, at, n).unwrap();
        let from = linked::kept_from(home, at, n, &copy);
        (String::from_utf8(copy).unwrap(), from)
    };
    all.into_iter().map(told).collect()
}

fn of(docs: &[&str]) -> linked::Origin {
    Some(docs.iter().map(|one| (*one).to_owned()).collect())
}

#[test]
fn each_copy_of_a_file_says_which_document_it_came_from() {
    let mut room = room(BOTH);
    let at = room.root.join("a.md");
    let now = |room: &Room| linked::said_from(&room.home, &at);
    room.doc("a.md", "one\n");
    room.round();
    assert_eq!(now(&room), Some(of(&["the a.md"])));
    room.doc("a.md", "two\n");
    room.round();
    room.file("a.md", "three\n");
    assert_eq!(room.round(), [Act::Bring]);
    room.doc("a.md", "four\n");
    room.round();
    let from = |says: &str| (says.to_owned(), of(&["the a.md"]));
    assert_eq!(copies(&room.home, &at), [from("one\n"), from("three\n")]);

    room.lets_go().unwrap();
    assert!(!at.exists());
    assert_eq!(
        now(&room),
        Some(None),
        "what is there next may be of anybody"
    );
}

#[test]
fn what_was_there_before_tisty_came_from_no_document() {
    let mut room = room(BOTH);
    let at = room.root.join("a.md");
    room.file("a.md", "theirs\n");
    room.doc("a.md", "mine\n");
    assert_eq!(room.round(), [Act::Wait(Why::Stranger)]);
    let yes = Answer {
        keep: Side::Doc,
        here: printed(b"mine\n"),
        there: Some(printed(b"theirs\n")),
        anew: false,
    };
    room.book(|book, root| book.answer(&root.join("a.md"), yes));
    assert_eq!(room.round(), [Act::Write]);
    assert_eq!(copies(&room.home, &at), [("theirs\n".to_owned(), of(&[]))]);

    let mut same = self::room(BOTH);
    let at = same.root.join("a.md");
    same.file("a.md", "one\n");
    same.doc("a.md", "one\n");
    assert_eq!(same.round(), [Act::Note]);
    assert_eq!(linked::said_from(&same.home, &at), Some(of(&["the a.md"])));
}

#[test]
fn a_file_another_program_connects_after_is_left_as_it_is() {
    let mut room = room(BOTH);
    room.doc("settings.json", "{\"a\": 1}\n");
    assert_eq!(room.round(), [Act::Write]);
    let theirs = "{\"a\": 1, \"mcpServers\": {\"x\": {}}}\n";
    room.file("settings.json", theirs);
    room.doc("settings.json", "{\"a\": 2}\n");
    assert_eq!(room.round(), [Act::Wait(Why::Connects)]);
    assert_eq!(room.says("settings.json").as_deref(), Some(theirs));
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
        shaped: None,
        plain: false,
        others: false,
        paused: false,
        partly: false,
        keys: None,
        calling: None,
        short: Ways::default(),
        part: None,
        comes: None,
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
        anew: false,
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
        before: Vec::new(),
        words: print,
        finish: Finish::default(),
        came: false,
        hid: 0,
        dropped: false,
        apart: false,
        shaped: false,
        part: None,
    };
    book.agree(&room.home, row, "two\n").unwrap();
    let row = book.row(&two).cloned().unwrap();
    let now = [one.as_path(), two.as_path()];
    let took = take_away(&room.home, &mut book, &room.root, &row, &now);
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

#[test]
fn a_pause_said_while_a_round_goes_on_stands_after_it() {
    struct Pauses<'a>(&'a Path);
    impl Desk for Pauses<'_> {
        fn bring(&mut self, _: &str, _: &str, _: &str) -> Result<(), Why> {
            let mut book = Book::open(self.0, "dev_here").unwrap();
            let all = crate::mirror::Pause {
                mirror: "m".into(),
                doc: None,
                place: None,
            };
            book.pause(all, true);
            book.keep(self.0).unwrap();
            Ok(())
        }
    }
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.round();
    room.file("a.md", "two\n");
    let mut book = Book::open(&room.home, "dev_here").unwrap();
    let thing = Thing {
        from: "m/out",
        doc: "a.md",
        words: "one\n",
        root: &room.root,
        at: room.root.join("a.md"),
        form: &room.form,
        ways: BOTH,
        asks: Ways::default(),
        elsewhere: false,
        first: false,
        born: Finish::default(),
        shaped: None,
        plain: false,
        others: false,
        paused: false,
        partly: false,
        keys: None,
        calling: None,
        short: Ways::default(),
        part: None,
        comes: None,
    };
    let told = round(&room.home, &mut book, &[thing], &mut Pauses(&room.home));
    assert_eq!(told[0].act, Act::Bring);
    let now = Book::open(&room.home, "dev_here").unwrap();
    assert!(now.paused("m", "a.md", "out"));
}

#[test]
fn a_yes_over_a_file_says_nothing_once_that_file_is_gone() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.doc("b.md", "one\n");
    room.round();
    room.doc("a.md", "mine\n");
    room.file("a.md", "theirs\n");
    assert_eq!(room.round()[0], Act::Wait(Why::Both));
    let yes = Answer {
        keep: Side::Doc,
        here: printed(b"mine\n"),
        there: Some(printed(b"theirs\n")),
        anew: false,
    };
    room.book(|book, root| book.answer(&root.join("a.md"), yes));
    let away = room.root.with_file_name("away");
    std::fs::rename(&room.root, &away).unwrap();
    std::fs::create_dir(&room.root).unwrap();
    room.round();
    assert_eq!(room.says("a.md"), None, "written where the disk was");
    std::fs::remove_dir_all(&room.root).unwrap();
    std::fs::rename(&away, &room.root).unwrap();
    room.round();
    assert_eq!(room.docs["a.md"], "mine\n");
}

#[test]
fn two_names_the_disk_takes_for_one_file_are_two_for_it() {
    let mut room = room(BOTH);
    let (one, other) = ("A\u{3a3} b.md", "a\u{3c3} b.md");
    room.file(one, "x\n");
    let same = room.says(other).is_some();
    std::fs::remove_file(room.root.join(one)).unwrap();
    if !same {
        return;
    }
    room.doc(one, "x\n");
    room.doc(other, "x\n");
    assert_eq!(room.round(), [Act::Wait(Why::Two); 2]);
}

#[test]
fn a_file_back_to_what_it_said_two_writes_ago_does_not_undo_the_document() {
    let mut room = room(BOTH);
    for words in ["one\n", "two\n", "three\n"] {
        room.doc("a.md", words);
        room.round();
    }
    room.file("a.md", "one\n");
    assert_eq!(room.round(), [Act::Wait(Why::Older)]);
    assert_eq!(room.docs["a.md"], "three\n");
}

#[test]
fn a_folder_that_becomes_a_link_while_it_is_brought_is_not_written_through() {
    struct Turns<'a> {
        root: &'a Path,
        outside: &'a Path,
    }
    impl Desk for Turns<'_> {
        fn bring(&mut self, _: &str, _: &str, _: &str) -> Result<(), Why> {
            std::fs::rename(self.root.join("in"), self.root.join("was")).unwrap();
            linked_folder(&self.root.join("in"), self.outside);
            Ok(())
        }
    }
    let mut room = room(BOTH);
    std::fs::create_dir(room.root.join("in")).unwrap();
    room.doc("in/a.md", "one\n\ntwo\n\nthree\n");
    room.round();
    let theirs = "one\n\ntwo\n\nTHREE\n";
    room.file("in/a.md", theirs);
    let outside = room.root.with_file_name("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("a.md"), theirs).unwrap();
    let mut book = Book::open(&room.home, "dev_here").unwrap();
    let thing = Thing {
        from: "m/out",
        doc: "in/a.md",
        words: "ONE\n\ntwo\n\nthree\n",
        root: &room.root,
        at: room.root.join("in/a.md"),
        form: &room.form,
        ways: BOTH,
        asks: Ways::default(),
        elsewhere: false,
        first: false,
        born: Finish::default(),
        shaped: None,
        plain: false,
        others: false,
        paused: false,
        partly: false,
        keys: None,
        calling: None,
        short: Ways::default(),
        part: None,
        comes: None,
    };
    let mut desk = Turns {
        root: &room.root,
        outside: &outside,
    };
    round(&room.home, &mut book, &[thing], &mut desk);
    let said = std::fs::read_to_string(outside.join("a.md")).unwrap();
    assert_eq!(said, theirs);
}

const WITH_A_KEY: &str = "one\n\nAPI_TOKEN=ghp_FAKEsecretTOKEN1234567890abcdefgh\n";

#[test]
fn a_document_with_a_password_goes_out_only_once_the_person_says_so() {
    let mut room = room(OUT);
    room.doc("a.md", "one\n");
    assert_eq!(room.round(), [Act::Write]);
    room.doc("a.md", WITH_A_KEY);
    room.doc("b.md", WITH_A_KEY);
    for (said, why) in [
        (None, Why::Keys),
        (Some(Says(Err(Why::Secret))), Why::Secret),
    ] {
        room.keys = said;
        assert_eq!(room.round(), [Act::Wait(why), Act::Wait(why)]);
        assert_eq!(
            room.says("a.md").unwrap(),
            "one\n",
            "the file stays as it was"
        );
        assert_eq!(room.says("b.md"), None);
    }
    room.keys = Some(Says(Ok(())));
    assert_eq!(room.round(), [Act::Write, Act::Write]);
    assert_eq!(room.says("a.md").unwrap(), WITH_A_KEY);
    room.keys = None;
    assert_eq!(
        room.round(),
        [Act::Rest, Act::Rest],
        "what is there already is not asked about"
    );
}

#[test]
fn a_join_that_would_take_a_password_out_waits_with_nothing_brought_either() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n\ntwo\n\nthree\n");
    room.round();
    let mine = "one\n\ntwo\n\nthree\n\nAPI_TOKEN=ghp_FAKEsecretTOKEN1234567890abcdefgh\n";
    room.doc("a.md", mine);
    room.file("a.md", "ONE\n\ntwo\n\nthree\n");
    assert_eq!(room.round(), [Act::Wait(Why::Keys)]);
    assert_eq!(room.docs["a.md"], mine);
    assert_eq!(room.says("a.md").unwrap(), "ONE\n\ntwo\n\nthree\n");
    room.keys = Some(Says(Ok(())));
    assert_eq!(room.round(), [Act::Weave]);
    assert_eq!(room.says("a.md").unwrap(), mine.replace("one", "ONE"));
}

/// A document whose file came with a password, which is covered in it.
fn covered_room(first: &str) -> Room {
    let mut room = room(BOTH);
    room.doc("a.md", first);
    assert_eq!(room.round(), [Act::Write]);
    room.brings = Some(Brings(Ok(false)));
    room.file("a.md", WITH_A_KEY);
    assert_eq!(room.round(), [Act::Bring]);
    let words = &room.docs["a.md"];
    assert!(crate::veiled::holds_a_mark(words) && !words.contains("ghp_"));
    assert_eq!(room.says("a.md").unwrap(), WITH_A_KEY);
    assert_eq!(room.round(), [Act::Rest]);
    room
}

#[test]
fn a_file_whose_password_came_covered_only_comes_in_until_it_has_none() {
    let mut room = covered_room("one\n");
    let is_as_it_was = |room: &Room| assert_eq!(room.says("a.md").unwrap(), WITH_A_KEY);
    room.doc("a.md", "one\n\nno mark\n");
    assert_eq!(room.round(), [Act::Wait(Why::OnlyBack)]);
    is_as_it_was(&room);
    room.book(|book, _| book.forget_bases());
    assert!(matches!(room.round()[..], [Act::Wait(_)]));
    is_as_it_was(&room);

    room.file("a.md", "one\n\nno password\n");
    assert_eq!(room.round(), [Act::Wait(Why::Both)]);
    let yes = Answer {
        keep: Side::File,
        here: printed(b"one\n\nno mark\n"),
        there: Some(printed(b"one\n\nno password\n")),
        anew: false,
    };
    room.book(|book, root| book.answer(&root.join("a.md"), yes));
    assert_eq!(room.round(), [Act::Bring]);
    room.doc("a.md", "mine\n");
    assert_eq!(room.round(), [Act::Write]);
}

#[test]
fn a_file_that_came_covered_is_the_persons_to_delete_and_its_document_may_make_it_again() {
    let mut room = covered_room("one\n");
    let at = room.root.join("a.md");
    room.book(|book, _| assert!(!book.keeps(&at, WITH_A_KEY, "")));
    std::fs::remove_file(&at).unwrap();
    room.doc("a.md", "mine\n");
    assert_eq!(room.round(), [Act::Wait(Why::Gone)]);
    let yes = Answer {
        keep: Side::Doc,
        here: printed(b"mine\n"),
        there: None,
        anew: false,
    };
    room.book(|book, _| book.answer(&at, yes));
    assert_eq!(room.round(), [Act::Write]);
    assert_eq!(room.says("a.md").unwrap(), "mine\n");

    let mut room = covered_room("one\n");
    std::fs::remove_file(room.root.join("a.md")).unwrap();
    room.docs.clear();
    room.doc("b.md", "other\n");
    assert_eq!(room.round(), [Act::Write], "its folder is not lost");
}

#[test]
fn what_came_covered_asks_nothing_when_all_that_was_agreed_is_forgotten() {
    let mut room = covered_room("one\n");
    room.book(|book, _| book.forget_bases());
    assert_eq!(room.round(), [Act::Note]);
    room.doc("a.md", "one\n");
    assert_eq!(room.round(), [Act::Wait(Why::OnlyBack)]);
}

#[test]
fn the_values_a_document_says_go_on_both_ways_in_a_file_of_variables() {
    let mut room = room(BOTH);
    room.brings = Some(Brings(Ok(false)));
    room.doc(".env.example", "PORT=3000\nMODE=dev\n");
    assert_eq!(room.round(), [Act::Write]);
    room.file(".env.example", "PORT=4000\nMODE=dev\n");
    assert_eq!(room.round(), [Act::Bring]);
    assert_eq!(room.docs[".env.example"], "PORT=4000\nMODE=dev\n");
    room.doc(".env.example", "PORT=4000\n");
    assert_eq!(room.round(), [Act::Write]);
}

#[test]
fn a_password_written_in_the_document_by_hand_does_not_let_its_file_be_written() {
    let mut room = covered_room("one\n");
    room.doc("a.md", WITH_A_KEY);
    room.round();
    assert_eq!(room.round(), [Act::Rest]);
    room.doc("a.md", &format!("{WITH_A_KEY}\nmine\n"));
    assert_eq!(room.round(), [Act::Wait(Why::OnlyBack)]);
    assert_eq!(room.says("a.md").unwrap(), WITH_A_KEY);

    room.brings = Some(Brings(Ok(true)));
    room.doc("a.md", WITH_A_KEY);
    room.round();
    room.doc("a.md", "mine\n");
    assert_eq!(room.round(), [Act::Write]);
}

#[test]
fn a_mirror_that_is_taken_away_leaves_the_file_whose_password_it_covered() {
    let room = covered_room("one\n");
    assert_eq!(room.lets_go().unwrap(), []);
    assert_eq!(room.says("a.md").unwrap(), WITH_A_KEY);
}

#[test]
fn what_came_covered_comes_as_it_is_once_the_person_says_so_and_goes_out_again() {
    let mut room = covered_room("one\n");
    room.brings = Some(Brings(Err(Why::Keys)));
    assert_eq!(room.round(), [Act::Rest]);
    room.brings = Some(Brings(Ok(true)));
    assert_eq!(room.round(), [Act::Bring]);
    assert_eq!(room.docs["a.md"], WITH_A_KEY);
    room.doc("a.md", &format!("{WITH_A_KEY}\nmine\n"));
    assert_eq!(room.round(), [Act::Write]);
}

#[test]
fn a_password_that_comes_waits_for_the_person_or_stays_out_as_they_said() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n\ntwo\n");
    room.round();
    room.file("a.md", WITH_A_KEY);
    for why in [Why::Keys, Why::Secret] {
        room.brings = Some(Brings(Err(why)));
        assert_eq!(room.round(), [Act::Wait(why)]);
        assert_eq!(room.docs["a.md"], "one\n\ntwo\n");
    }
    room.doc("a.md", "one\n\nTWO\n");
    room.brings = Some(Brings(Ok(false)));
    assert_eq!(room.round(), [Act::Wait(Why::Both)], "never joined to it");
    assert_eq!(room.says("a.md").unwrap(), WITH_A_KEY);
}

#[test]
fn a_document_that_came_covered_from_another_computer_leaves_the_file_of_this_one() {
    let mut there = covered_room("one\n");
    let words = there.docs.remove("a.md").unwrap();
    for said in [Ok(false), Err(Why::Keys)] {
        let mut here = room(BOTH);
        here.doc("a.md", &words);
        here.file("a.md", WITH_A_KEY);
        here.brings = Some(Brings(said));
        assert_eq!(here.round(), [Act::Note]);
        here.doc("a.md", "one\n");
        assert_eq!(here.round(), [Act::Wait(Why::OnlyBack)]);
        assert_eq!(here.says("a.md").unwrap(), WITH_A_KEY);
    }
}

#[test]
fn a_yes_to_the_words_does_not_answer_for_their_password_and_is_not_lost_by_it() {
    let mut room = room(OUT);
    room.first = true;
    room.doc("a.md", WITH_A_KEY);
    assert_eq!(room.round(), [Act::Wait(Why::First)]);
    room.book(|book, root| {
        let yes = Answer {
            keep: Side::Doc,
            here: printed(WITH_A_KEY.as_bytes()),
            there: None,
            anew: false,
        };
        book.answer(&root.join("a.md"), yes);
    });
    assert_eq!(room.round(), [Act::Wait(Why::Keys)]);
    assert_eq!(room.round(), [Act::Wait(Why::Keys)]);
    room.keys = Some(Says(Ok(())));
    assert_eq!(room.round(), [Act::Write]);
}

#[test]
fn words_with_a_covered_secret_never_take_the_place_of_the_secret() {
    use crate::veiled::{Hides, Seal, holds_a_mark, veiled};
    let mut room = room(OUT);
    let whole = "API_TOKEN=ghp_FAKEsecretTOKEN1234567890abcdefgh\n";
    room.doc("a.md", whole);
    room.keys = Some(Says(Ok(())));
    assert_eq!(room.round(), [Act::Write]);
    let covered = veiled(whole, Hides::Known, &Seal::new([0; 32], "x")).text;
    assert!(holds_a_mark(&covered));
    room.doc("a.md", &covered);
    assert!(matches!(room.round()[..], [Act::Wait(_)]));
    assert_eq!(room.says("a.md").unwrap(), whole);
}

// Does something the moment the round is about to write or bring its second document.
struct Meanwhile<'a, F: FnMut() -> Result<(), Why>> {
    asked: usize,
    docs: Docs<'a>,
    does: F,
}

impl<F: FnMut() -> Result<(), Why>> Desk for Meanwhile<'_, F> {
    fn bring(&mut self, doc: &str, was: &str, words: &str) -> Result<(), Why> {
        self.docs.bring(doc, was, words)
    }

    fn stands(&mut self, _: &str, _: &str, _: &Path) -> Result<(), Why> {
        self.asked += 1;
        match self.asked {
            1 => (self.does)(),
            _ => Ok(()),
        }
    }
}

fn two_with(room: &mut Room, does: impl FnMut() -> Result<(), Why>) -> Vec<Act> {
    let was = room.docs.clone();
    let things: Vec<Thing> = was
        .iter()
        .map(|(doc, words)| Thing {
            from: "m/out",
            doc,
            words,
            root: &room.root,
            at: room.root.join(doc),
            form: &room.form,
            ways: BOTH,
            asks: Ways::default(),
            elsewhere: false,
            first: false,
            born: Finish::default(),
            shaped: None,
            plain: false,
            others: false,
            paused: false,
            partly: false,
            keys: None,
            calling: None,
            short: Ways::default(),
            part: None,
            comes: None,
        })
        .collect();
    let mut book = Book::open(&room.home, "dev_here").unwrap();
    let mut desk = Meanwhile {
        asked: 0,
        docs: Docs(&mut room.docs),
        does,
    };
    let told = round(&room.home, &mut book, &things, &mut desk);
    told.into_iter().map(|one| one.act).collect()
}

#[test]
fn what_the_person_takes_back_while_a_round_goes_on_stops_the_next_write() {
    use crate::mirror::{Grant, Pause};
    let ready = || {
        let mut room = room(BOTH);
        room.doc("a.md", "one\n");
        room.doc("b.md", "one\n");
        let grant = Grant {
            said: "print".into(),
            ..Grant::default()
        };
        room.book(|book, _| book.grant("m", Some(grant)));
        room
    };
    let mut one = ready();
    let home = one.home.clone();
    let pause = || {
        let all = Pause {
            mirror: "m".into(),
            doc: Some("b.md".into()),
            place: Some("out".into()),
        };
        Book::change(&home, "dev_here", |book| book.pause(all, true)).unwrap();
        Ok(())
    };
    let told = two_with(&mut one, pause);
    assert_eq!(told, [Act::Write, Act::Wait(Why::Paused)]);
    assert_eq!(one.says("b.md"), None);
    let now = Book::open(&home, "dev_here").unwrap();
    let row = now.row(&one.root.join("a.md")).unwrap();
    assert!(now.paused("m", "b.md", "out") && row.doc == "a.md");
    assert_eq!(now.words(&home, &row.at).as_deref(), Some("one\n"));

    let mut other = ready();
    let home = other.home.clone();
    let back = || {
        Book::change(&home, "dev_here", |book| book.grant("m", None)).unwrap();
        Ok(())
    };
    let told = two_with(&mut other, back);
    assert_eq!(told, [Act::Write, Act::Wait(Why::Unagreed)]);
    let now = Book::open(&home, "dev_here").unwrap();
    assert!(now.granted("m", "print").is_none(), "and it stays so");

    let mut last = ready();
    let told = two_with(&mut last, || Err(Why::Shut));
    assert_eq!(told, [Act::Wait(Why::Shut), Act::Write]);
    assert_eq!(last.says("a.md"), None);
}

#[test]
fn an_edit_undone_outside_comes_in_as_any_other() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.round();
    room.doc("a.md", "two\n");
    room.round();
    for words in ["three\n", "two\n"] {
        room.file("a.md", words);
        assert_eq!(room.round(), [Act::Bring], "{words}");
        assert_eq!(room.docs["a.md"], words);
    }
    room.file("a.md", "one\n");
    assert_eq!(room.round(), [Act::Wait(Why::Older)]);
}

#[test]
fn a_file_with_a_covered_secret_never_takes_the_place_of_the_secret_in_its_document() {
    use crate::veiled::{Hides, Seal, holds_a_mark, veiled};
    let token = "ghp_FAKEsecretTOKEN1234567890abcdefgh";
    for whole in [
        format!("API_TOKEN={token}\n"),
        format!("Sign in with {token} first.\n"),
    ] {
        let mut room = room(BOTH);
        room.doc("a.md", &whole);
        room.keys = Some(Says(Ok(())));
        assert_eq!(room.round(), [Act::Write]);
        let covered = veiled(&whole, Hides::Known, &Seal::new([0; 32], "x")).text;
        assert!(holds_a_mark(&covered), "{covered}");
        room.file("a.md", &covered);
        assert_eq!(room.round(), [Act::Wait(Why::Marked)]);
        assert_eq!(room.docs["a.md"], whole);
    }
}

#[test]
fn a_file_that_cannot_come_covered_says_why_and_comes_as_it_is_once_the_person_says_so() {
    let key = concat!("token ghp_", "FAKEsecretTOKEN1234567890abcdefgh\n");
    let marked = veiled(key, Hides::Known, &any_seal()).text;
    for (theirs, why) in [
        (format!("{marked}more\n"), Why::Marked),
        (format!("{key}{IN_A_LINK}"), Why::Showing),
        (IN_A_LINK.to_owned(), Why::Showing),
    ] {
        let mut room = room(BOTH);
        room.doc("a.md", "one\n");
        room.round();
        room.file("a.md", &theirs);
        for (said, act) in [
            (None, Act::Wait(why)),
            (Some(Err(Why::Secret)), Act::Wait(Why::Secret)),
        ] {
            room.whole = Some(Whole(said));
            assert_eq!(room.round(), [act]);
            assert_eq!(room.docs["a.md"], "one\n");
        }
        room.whole = Some(Whole(Some(Ok(()))));
        assert_eq!(room.round(), [Act::Bring]);
        assert_eq!(room.docs["a.md"], theirs);
        assert_eq!(room.says("a.md").unwrap(), theirs);
        assert_eq!(room.round(), [Act::Rest]);
        if why == Why::Marked {
            room.doc("a.md", &format!("{theirs}mine\n"));
            assert_eq!(room.round(), [Act::Wait(Why::Covered)]);
            assert_eq!(room.says("a.md").unwrap(), theirs);
        }
    }
}

#[test]
fn a_file_that_came_covered_and_then_has_marks_of_its_own_comes_as_it_is_with_a_yes() {
    let mut room = covered_room("one\n");
    let marks = veiled(WITH_A_KEY, Hides::Known, &any_seal()).text;
    let theirs = format!("{WITH_A_KEY}{marks}");
    room.file("a.md", &theirs);
    (room.brings, room.whole) = (None, Some(Whole(Some(Ok(())))));
    assert_eq!(room.round(), [Act::Bring]);
    assert_eq!(room.docs["a.md"], theirs);
    room.doc("a.md", &format!("{theirs}mine\n"));
    assert_eq!(room.round(), [Act::Wait(Why::Covered)]);
    assert_eq!(room.says("a.md").unwrap(), theirs);
}

#[test]
fn a_choice_is_kept_whichever_way_the_file_was_spelled_when_it_was_made() {
    let mut room = room(BOTH);
    let (one, other) = ("A\u{3a3} b.md", "a\u{3c3} b.md");
    room.file(one, "x\n");
    let same = room.says(other).is_some();
    std::fs::remove_file(room.root.join(one)).unwrap();
    if !same {
        return;
    }
    room.doc(one, "x\n");
    room.doc(other, "y\n");
    assert_eq!(room.round(), [Act::Wait(Why::Two); 2]);
    room.book(|book, root| book.choose(&root.join(one), other, [one, other]));
    assert_eq!(room.round(), [Act::Wait(Why::Two), Act::Write]);
    assert_eq!(room.says(one).as_deref(), Some("y\n"));
    assert_eq!(room.round(), [Act::Wait(Why::Two), Act::Rest]);
}

#[test]
fn a_file_whose_accents_are_written_another_way_leaves_no_old_one_behind() {
    let mut room = room(BOTH);
    let (was, now) = ("Cafe\u{301}.md", "Caf\u{e9}.md");
    let mut turn = |doc_at: &str| {
        let mut book = Book::open(&room.home, "dev_here").unwrap();
        let thing = Thing {
            from: "m/out",
            doc: "one",
            words: "one\n",
            root: &room.root,
            at: room.root.join(doc_at),
            form: &room.form,
            ways: BOTH,
            asks: Ways::default(),
            elsewhere: false,
            first: false,
            born: Finish::default(),
            shaped: None,
            plain: false,
            others: false,
            paused: false,
            partly: false,
            keys: None,
            calling: None,
            short: Ways::default(),
            part: None,
            comes: None,
        };
        let mut desk = Docs(&mut room.docs);
        round(&room.home, &mut book, &[thing], &mut desk).len()
    };
    turn(was);
    assert_eq!(turn(now), 2, "the old one is told");
    assert_eq!(turn(now), 1);
    assert_eq!(room.says(now).as_deref(), Some("one\n"));
    assert_eq!(std::fs::read_dir(&room.root).unwrap().count(), 1);
}

fn yes_to_the_document(words: &str) -> Answer {
    Answer {
        keep: Side::Doc,
        here: printed(words.as_bytes()),
        there: None,
        anew: false,
    }
}

#[test]
fn a_yes_said_with_its_file_there_is_none_once_its_disk_is_away() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.doc("b.md", "one\n");
    room.round();
    room.waits.insert("a.md");
    room.doc("a.md", "mine\n");
    assert_eq!(room.round()[0], Act::Wait(Why::Others));
    room.book(|book, root| book.answer(&root.join("a.md"), yes_to_the_document("mine\n")));

    let away = room.root.with_file_name("away");
    std::fs::rename(&room.root, &away).unwrap();
    std::fs::create_dir_all(&room.root).unwrap();
    room.round();
    assert_eq!(room.says("a.md"), None, "written where no disk is");

    std::fs::remove_dir_all(&room.root).unwrap();
    std::fs::rename(&away, &room.root).unwrap();
    room.round();
    assert_eq!(room.docs["a.md"], "mine\n");
}

#[test]
fn a_file_made_again_still_knows_what_it_said_before_it_was_gone() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.doc("b.md", "one\n");
    room.round();
    std::fs::remove_file(room.root.join("a.md")).unwrap();
    room.doc("a.md", "two\n");
    assert_eq!(room.round()[0], Act::Wait(Why::Gone));
    room.book(|book, root| book.answer(&root.join("a.md"), yes_to_the_document("two\n")));
    assert_eq!(room.round()[0], Act::Write);
    room.file("a.md", "one\n");
    assert_eq!(room.round()[0], Act::Wait(Why::Older));
    assert_eq!(room.docs["a.md"], "two\n");
}

#[test]
fn a_backup_taken_back_while_the_disk_is_away_is_not_undone_when_it_returns() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.doc("b.md", "one\n");
    room.round();
    room.doc("a.md", "older\n");
    room.book(|book, _| book.forget_bases());

    let away = room.root.with_file_name("away");
    std::fs::rename(&room.root, &away).unwrap();
    std::fs::create_dir_all(&room.root).unwrap();
    room.round();
    let written = room.says("a.md");
    std::fs::remove_dir_all(&room.root).unwrap();
    std::fs::rename(&away, &room.root).unwrap();
    room.round();
    assert_eq!(
        (room.docs["a.md"].as_str(), written),
        ("older\n", None),
        "what the document says, and what was written where no disk is"
    );
}

#[test]
fn a_yes_over_a_file_as_tisty_left_it_waits_for_its_disk() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.doc("b.md", "one\n");
    room.round();
    room.waits.insert("a.md");
    room.doc("a.md", "mine\n");
    let yes = Answer {
        there: Some(printed(b"one\n")),
        ..yes_to_the_document("mine\n")
    };
    room.book(|book, root| book.answer(&root.join("a.md"), yes));
    let away = room.root.with_file_name("away");
    std::fs::rename(&room.root, &away).unwrap();
    std::fs::create_dir_all(&room.root).unwrap();
    assert_eq!(room.round(), [Act::Wait(Why::NoPlace); 2]);
    std::fs::remove_dir_all(&room.root).unwrap();
    std::fs::rename(&away, &room.root).unwrap();
    assert_eq!(room.round(), [Act::Write, Act::Rest]);
    assert_eq!(room.says("a.md").as_deref(), Some("mine\n"));
}

#[test]
fn an_answer_or_a_backup_that_comes_during_a_round_stops_what_it_is_about() {
    let ready = || {
        let mut room = room(BOTH);
        room.doc("a.md", "one\n");
        room.doc("b.md", "one\n");
        room.round();
        room.doc("a.md", "two\n");
        room.doc("b.md", "two\n");
        room
    };
    let moving = Act::Wait(Why::Moving);
    let mut one = ready();
    let (home, at) = (one.home.clone(), one.root.join("b.md"));
    let told = two_with(&mut one, || {
        let said = yes_to_the_document("two\n");
        Book::change(&home, "dev_here", |book| book.answer(&at, said)).unwrap();
        Ok(())
    });
    assert_eq!(told, [Act::Write, moving]);
    let now = Book::open(&home, "dev_here").unwrap();
    assert!(now.answered(&at).is_some());

    let mut other = ready();
    let home = other.home.clone();
    let told = two_with(&mut other, || {
        Book::change(&home, "dev_here", Book::forget_bases).unwrap();
        Ok(())
    });
    assert_eq!(told, [Act::Write, moving]);
    let now = Book::open(&home, "dev_here").unwrap();
    assert_eq!(
        now.rows().count(),
        0,
        "it speaks of documents that are no more"
    );
    assert_eq!(now.files().count(), 2);
}

#[test]
fn a_choice_made_again_under_another_spelling_is_the_one_that_stands() {
    let mut book = Book::fresh("dev_here");
    let (one, other) = (Path::new("/a/caf\u{e9}.md"), Path::new("/a/cafe\u{301}.md"));
    book.choose(one, "first", []);
    book.choose(other, "second", []);
    let same = crate::mirror::book::one_name(one) == crate::mirror::book::one_name(other);
    let told = if same { "second" } else { "first" };
    assert_eq!(book.chosen(one, []), Some(told));
}

#[test]
fn an_edit_that_comes_in_before_the_first_yes_does_not_give_it() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.round();
    let row = |book: &Book| book.rows().next().map(|row| row.from.clone());
    room.book(|book, _| {
        let from = row(book).unwrap();
        *book = {
            let mut fresh = Book::fresh("dev_here");
            let at = book.rows().next().unwrap().at.clone();
            fresh.known(
                &at,
                "a.md",
                "other/out",
                &printed(b"one\n"),
                Finish::default(),
            );
            assert!(!fresh.been(&from, "a.md"));
            fresh
        };
    });
    room.first = true;
    room.file("a.md", "two\n");
    assert_eq!(room.round(), [Act::Bring]);
    let book = Book::open(&room.home, "dev_here").unwrap();
    assert!(!book.been("m", "a.md"));
    room.doc("a.md", "three\n");
    assert_eq!(room.round(), [Act::Wait(Why::First)]);
}

struct Meddles<'a, F: FnMut()>(&'a mut BTreeMap<String, String>, F);

impl<F: FnMut()> Desk for Meddles<'_, F> {
    fn bring(&mut self, doc: &str, _: &str, words: &str) -> Result<(), Why> {
        self.0.insert(doc.to_owned(), words.to_owned());
        self.1();
        Ok(())
    }
}

fn meddled(room: &mut Room, meddles: impl Fn(&mut Book, &Path)) -> Vec<Act> {
    let (was, home, root) = (room.docs.clone(), room.home.clone(), room.root.clone());
    let things: Vec<Thing> = was
        .iter()
        .map(|(doc, words)| Thing {
            from: "m/out",
            doc,
            words,
            root: &root,
            at: root.join(doc),
            form: &room.form,
            ways: BOTH,
            asks: Ways::default(),
            elsewhere: false,
            first: false,
            born: Finish::default(),
            shaped: None,
            plain: false,
            others: false,
            paused: false,
            partly: false,
            keys: None,
            calling: None,
            short: Ways::default(),
            part: None,
            comes: None,
        })
        .collect();
    let mut book = Book::open(&home, "dev_here").unwrap();
    let does = || {
        let mut now = Book::open(&home, "dev_here").unwrap();
        meddles(&mut now, &root);
        now.keep(&home).unwrap();
    };
    let told = round(
        &home,
        &mut book,
        &things,
        &mut Meddles(&mut room.docs, does),
    );
    told.into_iter().map(|one| one.act).collect()
}

#[test]
fn a_yes_to_make_it_anew_is_for_the_words_it_was_said_of() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.doc("b.md", "one\n");
    room.round();
    std::fs::remove_dir_all(&room.root).unwrap();
    std::fs::create_dir_all(&room.root).unwrap();
    room.doc("c.md", "seen\n");
    assert_eq!(room.round(), [Act::Wait(Why::NoPlace); 3]);
    let yes = Answer {
        keep: Side::Doc,
        here: printed(b"seen\n"),
        there: None,
        anew: true,
    };
    room.book(|book, root| book.answer(&root.join("c.md"), yes));
    room.doc("c.md", "never seen\n");
    assert_eq!(room.round(), [Act::Wait(Why::NoPlace); 3]);
}

#[test]
fn a_disk_that_goes_away_while_a_round_goes_on_takes_no_new_file() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.doc("b.md", "one\n");
    room.round();
    room.file("a.md", "two\n");
    room.doc("c.md", "new\n");
    let away = room.root.with_file_name("away");
    let acts = meddled(&mut room, |_, root| {
        std::fs::rename(root, &away).unwrap();
        std::fs::create_dir_all(root).unwrap();
    });
    assert_eq!(room.says("c.md"), None, "{acts:?}");
}

fn things<'a>(room: &'a Room, form: &'a Form) -> Vec<Thing<'a>> {
    let all = room.docs.iter().map(|(doc, words)| Thing {
        from: "m/out",
        doc,
        words,
        root: &room.root,
        at: room.root.join(doc),
        form,
        ways: BOTH,
        asks: Ways::default(),
        elsewhere: false,
        first: false,
        born: Finish::default(),
        shaped: None,
        plain: false,
        others: false,
        paused: false,
        partly: false,
        keys: None,
        calling: None,
        short: Ways::default(),
        part: None,
        comes: None,
    });
    all.collect()
}

fn all_in(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut all = BTreeMap::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for one in std::fs::read_dir(folder).unwrap().flatten() {
            match one.path().is_dir() {
                true => folders.push(one.path()),
                // Held, some systems let nobody read it.
                false if one.path().extension().is_some_and(|ext| ext == "lock") => {}
                false => drop(all.insert(one.path(), std::fs::read(one.path()).unwrap())),
            }
        }
    }
    all
}

#[test]
fn what_is_foreseen_writes_nothing_and_an_answer_to_it_is_heard() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.round();
    room.doc("a.md", "mine\n");
    room.file("a.md", "theirs\n");
    room.doc("new.md", "new\n");
    let was = (all_in(&room.home), all_in(&room.root));
    let book = Book::open(&room.home, "dev_here").unwrap();
    let form = Form::default();
    let seen = foresee(&room.home, &book, &things(&room, &form));
    let acts: Vec<Act> = seen.iter().map(|one| one.act).collect();
    assert_eq!(acts, [Act::Wait(Why::Both), Act::Write]);
    assert_eq!((all_in(&room.home), all_in(&room.root)), was);
    assert_eq!(seen[1].there, None);

    let yes = Answer {
        keep: Side::Doc,
        here: seen[0].here.clone().unwrap(),
        there: seen[0].there.clone(),
        anew: seen[0].lost,
    };
    room.book(|book, root| book.answer(&root.join("a.md"), yes));
    assert_eq!(room.round(), [Act::Write; 2]);
    assert_eq!(room.says("a.md").as_deref(), Some("mine\n"));
}

#[test]
fn a_folder_that_lost_its_files_is_foreseen_so_and_its_answer_says_it() {
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.doc("b.md", "one\n");
    room.round();
    std::fs::remove_dir_all(&room.root).unwrap();
    std::fs::create_dir_all(&room.root).unwrap();
    let book = Book::open(&room.home, "dev_here").unwrap();
    let form = Form::default();
    let seen = foresee(&room.home, &book, &things(&room, &form));
    assert!(
        seen.iter()
            .all(|one| one.lost && one.act == Act::Wait(Why::NoPlace))
    );
    let yes = Answer {
        keep: Side::Doc,
        here: seen[0].here.clone().unwrap(),
        there: None,
        anew: true,
    };
    room.book(|book, root| book.answer(&root.join("a.md"), yes));
    assert_eq!(room.round(), [Act::Write, Act::Wait(Why::NoPlace)]);
}

#[test]
fn what_lets_a_file_be_written_is_told_which_one_it_is() {
    struct Barred(PathBuf);
    impl Desk for Barred {
        fn bring(&mut self, _: &str, _: &str, _: &str) -> Result<(), Why> {
            Err(Why::Failed)
        }

        fn stands(&mut self, _: &str, _: &str, at: &Path) -> Result<(), Why> {
            match at == self.0 {
                true => Err(Why::Unagreed),
                false => Ok(()),
            }
        }
    }
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.doc("b.md", "one\n");
    let mut book = Book::fresh("dev_here");
    let form = Form::default();
    let mut desk = Barred(room.root.join("b.md"));
    let told = round(&room.home, &mut book, &things(&room, &form), &mut desk);
    let acts: Vec<Act> = told.iter().map(|one| one.act).collect();
    assert_eq!(acts, [Act::Write, Act::Wait(Why::Unagreed)]);
    assert!(!room.root.join("b.md").exists());
}

// Whoever calls the round holds a lock of its own all along, as the app does.
#[test]
fn nothing_is_let_go_while_a_round_writes_and_nothing_is_left_halfway() {
    struct LetsGo<'a>(&'a Room, Vec<Halted>);
    impl Desk for LetsGo<'_> {
        fn bring(&mut self, _: &str, _: &str, _: &str) -> Result<(), Why> {
            Err(Why::Failed)
        }

        fn stands(&mut self, _: &str, _: &str, _: &Path) -> Result<(), Why> {
            let before = (all_in(&self.0.home), all_in(&self.0.root));
            self.1.push(self.0.lets_go().unwrap_err());
            assert_eq!((all_in(&self.0.home), all_in(&self.0.root)), before);
            Ok(())
        }
    }
    let mut room = room(BOTH);
    room.doc("a.md", "one\n");
    room.doc("b.md", "two\n");
    std::fs::create_dir_all(&room.home).unwrap();
    let outer = std::fs::File::create(room.home.join("round.lock")).unwrap();
    outer.lock().unwrap();

    let form = Form::default();
    let things = things(&room, &form);
    let mut book = Book::open(&room.home, "dev_here").unwrap();
    let mut desk = LetsGo(&room, Vec::new());
    let told = round(&room.home, &mut book, &things, &mut desk);
    let told: Vec<Act> = told.iter().map(|one| one.act).collect();
    assert_eq!(told, [Act::Write; 2]);
    assert_eq!(desk.1, [Unread::Busy, Unread::Busy].map(Halted::from));
    assert_eq!(
        (room.says("a.md"), room.says("b.md")),
        (Some("one\n".into()), Some("two\n".into()))
    );

    let told: Vec<Act> = room.lets_go().unwrap().iter().map(|one| one.act).collect();
    assert_eq!(told, [Act::Leave; 2], "with the round over, both go");
    assert_eq!((room.says("a.md"), room.says("b.md")), (None, None));
}

#[test]
fn a_file_known_by_two_names_the_disk_takes_for_one_is_let_go_of_by_both() {
    let mut room = room(BOTH);
    let (one, other) = ("A\u{3a3} b.md", "a\u{3c3} b.md");
    room.doc(one, "x\n");
    room.doc("z.md", "z\n");
    room.round();
    if room.says(other).is_none() {
        return;
    }
    let again = |book: &mut Book, root: &Path| {
        let row = book.row(&root.join(one)).unwrap().clone();
        let at = root.join(other);
        book.agree(&root.with_file_name("mirrors"), Row { at, ..row }, "x\n")
            .unwrap();
    };
    room.book(again);
    assert_eq!(
        Book::open(&room.home, "dev_here").unwrap().rows().count(),
        3
    );

    let told: Vec<Act> = room.lets_go().unwrap().iter().map(|one| one.act).collect();
    assert_eq!(told, [Act::Leave; 2]);
    assert_eq!(room.says(one), None);
    assert_eq!(
        Book::open(&room.home, "dev_here").unwrap().rows().count(),
        0
    );
}

/// A turn over that file was cut, and the folder it goes back to is not here.
fn cut_over(room: &Room, name: &str) {
    let cut = room.home.join("turn-1");
    std::fs::create_dir_all(&cut).unwrap();
    let step = serde_json::json!({
        "root": room.root.join("gone"), "at": room.root.join(name), "was": null, "will": "abc",
    });
    let note = serde_json::json!({ "v": 1, "steps": [step] });
    std::fs::write(cut.join("note.json"), note.to_string()).unwrap();
}

#[test]
fn a_file_halfway_is_named_and_left_as_it_is_while_the_others_go() {
    let mut room = room(OUT);
    room.doc("a.md", "first a");
    room.doc("b.md", "first b");
    assert_eq!(room.round(), [Act::Write; 2]);
    cut_over(&room, "a.md");
    room.doc("a.md", "second a");
    room.doc("b.md", "second b");
    assert_eq!(room.round(), [Act::Wait(Why::NoPlace), Act::Write]);
    assert_eq!(room.says("a.md").as_deref(), Some("first a\n"));

    // Nor does another document take it.
    room.docs.remove("a.md");
    room.doc("a.md+other", "second a");
    assert_eq!(room.round(), [Act::Wait(Why::NoPlace), Act::Rest]);
    assert_eq!(room.says("a.md").as_deref(), Some("first a\n"));

    std::fs::remove_dir_all(room.home.join("turn-1")).unwrap();
    assert_ne!(room.round()[0], Act::Wait(Why::NoPlace));
}
