//! Files of a folder outside that become documents, for a plugin that may bring them and nothing else.

use std::time::{Duration, SystemTime};

use tisty_core::api::syncing::mirror::{FILED, Lands, born_of, named as mirror_of};
use tisty_core::event::DeviceId;
use tisty_core::model::Hand;

use super::*;
use crate::making_links::link;
use crate::plugins::kept::mirrors::found::MOST_FILES;

const IN_ALONE: Ways = Ways {
    out: false,
    back: true,
};
const FROM: &str = "one.example/notes/notes";

fn only_in(whose: &Whose) -> Installed {
    holding(&whose.plugin, &["mirror.in"])
}

fn brings(at: &str) -> Union {
    let to = json!([{ "place": "notes", "at": at }]);
    let ways = json!({ "out": false, "back": true });
    serde_json::from_value(json!({ "of": {}, "to": to, "ways": ways, "comes": true })).unwrap()
}

struct Shore(Housed<Room>);

impl std::ops::Deref for Shore {
    type Target = Room;

    fn deref(&self) -> &Room {
        &self.0
    }
}

impl Shore {
    fn new() -> Self {
        Self::of(brings(""))
    }

    fn of(union: Union) -> Self {
        let shore = Self(Room::new(IN_ALONE));
        shore.sets(Some(union));
        shore.lands(Some(shore.folder));
        shore
    }

    /// The person says yes to it as it is, with that folder.
    fn lands(&self, folder: Option<FolderId>) {
        self.lands_of(Some(Lands { folder }));
    }

    fn lands_of(&self, lands: Option<Lands>) {
        self.agree();
        self.chooses(lands);
    }

    fn chooses(&self, lands: Option<Lands>) {
        let name = mirror_of(&whose(), "notes");
        let mine = |one: &Set<'_>| one.name() == name;
        let print = {
            let now = held(&self.session);
            let set = now.state.mirrors().find(mine);
            set.unwrap().print()
        };
        self.book(|book| {
            let was = book.granted(&name, &print).unwrap().clone();
            book.grant(&name, Some(Grant { lands, ..was }));
        });
    }

    /// Written a while ago, so nobody is still at it.
    fn leaves(&self, name: &str, words: impl AsRef<[u8]>) {
        let at = self.out.join(name);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, words).unwrap();
        self.dated(name, SystemTime::now() - Duration::from_secs(60));
    }

    fn dated(&self, name: &str, at: SystemTime) {
        let file = std::fs::File::options()
            .write(true)
            .open(self.out.join(name));
        file.unwrap().set_modified(at).unwrap();
    }

    /// The place as the person gave it, told that only those files come.
    fn only(&self, endings: &[&str]) {
        let at = self.given(&whose());
        let mut all: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&at).unwrap()).unwrap();
        all[0]["endings"] = json!(endings);
        std::fs::write(at, all.to_string()).unwrap();
    }

    fn goes_in(&self) -> Told {
        self.round_with(&|one| Some(only_in(one)))
    }

    fn acts_in(&self) -> Vec<Act> {
        acts(self.goes_in())
    }

    fn docs(&self) -> Vec<Kept> {
        let mut all: Vec<_> = held(&self.session).state.docs.values().cloned().collect();
        all.sort_by(|a, b| a.title.cmp(&b.title));
        all
    }

    fn bodies(&self) -> Vec<String> {
        self.docs().iter().map(|one| self.body(one.id)).collect()
    }

    fn commits(&self, op: Op) {
        held(&self.session).commit(op).unwrap();
    }

    /// Every file and folder there, with what each says and when it was written.
    fn outside(&self) -> BTreeMap<PathBuf, Option<(Vec<u8>, SystemTime)>> {
        fn through(at: &Path, all: &mut BTreeMap<PathBuf, Option<(Vec<u8>, SystemTime)>>) {
            for one in std::fs::read_dir(at).unwrap().flatten() {
                let (at, told) = (one.path(), one.metadata().unwrap());
                if told.is_dir() {
                    through(&at, all);
                }
                let says = told.is_file().then(|| std::fs::read(&at).unwrap());
                all.insert(at, says.map(|says| (says, told.modified().unwrap())));
            }
        }
        let mut all = BTreeMap::new();
        through(&self.out, &mut all);
        all
    }
}

#[test]
fn each_file_comes_in_once_and_follows_its_file_with_leave_to_bring_and_no_other() {
    let shore = Shore::new();
    shore.leaves("One.md", "# One\r\n\r\nFirst.\r\n");
    shore.leaves("deep/er/Two.txt", "Two\n");
    let told = shore.goes_in();
    assert!(told.born);
    assert_eq!(acts(told), [Act::Bring, Act::Bring]);
    assert_eq!(shore.bodies(), ["# One\n\nFirst.\n", "Two\n"]);
    assert!(
        shore
            .docs()
            .iter()
            .all(|one| one.folder == Some(shore.folder))
    );
    let told = shore.goes_in();
    assert!(!told.born);
    assert_eq!(acts(told), [Act::Rest, Act::Rest]);

    shore.leaves("Three.md", "# Three\n");
    shore.leaves("One.md", "# One\n\nSecond.\n");
    let before = shore.outside();
    let told = shore.acts_in();
    assert_eq!(told.iter().filter(|one| **one == Act::Bring).count(), 2);
    assert_eq!(shore.bodies(), ["# One\n\nSecond.\n", "# Three\n", "Two\n"]);
    assert_eq!(shore.acts_in(), [Act::Rest; 3]);
    assert_eq!(shore.outside(), before, "nothing goes out");
}

#[test]
fn only_the_files_the_person_was_told_of_come_and_one_of_before_waits() {
    let shore = Shore::new();
    shore.leaves("Before.txt", "Before\n");
    assert_eq!(shore.acts_in(), [Act::Bring]);

    shore.only(&["md"]);
    shore.leaves("One.MD", "# One\n");
    shore.leaves("deep/Two.txt", "Two\n");
    shore.leaves("Before.txt", "After\n");
    let told = shore.goes_in();
    assert_eq!(whys(&told), [Why::Unagreed]);
    assert_eq!(acts(told), [Act::Bring]);
    assert_eq!(shore.bodies(), ["Before\n", "# One\n"]);

    shore.only(&[]);
    assert!(shore.goes_in().born);
    assert_eq!(shore.bodies(), ["After\n", "# One\n", "Two\n"]);
}

#[test]
fn files_that_do_not_come_take_no_room_of_those_that_do() {
    let shore = Shore::new();
    shore.only(&["md"]);
    for n in 0..=MOST_FILES {
        std::fs::write(shore.out.join(format!("{n:05}.txt")), "").unwrap();
    }
    shore.leaves("One.md", "# One\n");
    let told = shore.goes_in();
    assert_eq!(whys(&told), []);
    assert_eq!(acts(told), [Act::Bring]);
}

#[test]
fn what_comes_is_nobodys_yes() {
    let shore = Shore::new();
    shore.leaves("One.md", "# One\n");
    shore.goes_in();
    let kept = &shore.docs()[0];
    assert!(kept.hands.contains(&Hand::Mirror(FROM.into())), "{kept:?}");
    assert_eq!(kept.agreed, None);
}

#[test]
fn a_document_the_person_changed_waits_and_nothing_goes_over_it() {
    let shore = Shore::new();
    shore.leaves("One.md", "# One\n");
    shore.goes_in();
    let id = shore.docs()[0].id;
    shore.types(id, "# One\n\nMine.\n");
    let before = shore.outside();
    assert_eq!(shore.acts_in(), [Act::Wait(Why::OnlyBack)]);
    assert_eq!(shore.outside(), before);
    shore.leaves("One.md", "# One\n\nTheirs.\n");
    assert_eq!(shore.acts_in(), [Act::Wait(Why::Both)]);
    assert_eq!(shore.body(id), "# One\n\nMine.\n");

    shore.types(id, "# One\n\nTheirs.\n");
    assert_eq!(shore.acts_in(), [Act::Note], "they say the same again");
    shore.leaves("One.md", "# One\n\nMore.\n");
    assert_eq!(shore.acts_in(), [Act::Bring]);
}

#[test]
fn a_file_deleted_outside_leaves_its_document_and_goes_on_if_it_comes_back() {
    let shore = Shore::new();
    shore.leaves("One.md", "# One\n");
    shore.leaves("Two.md", "# Two\n");
    shore.goes_in();
    std::fs::remove_file(shore.out.join("One.md")).unwrap();
    assert_eq!(shore.acts_in(), [Act::Wait(Why::Gone), Act::Rest]);
    assert_eq!(shore.bodies(), ["# One\n", "# Two\n"]);
    shore.leaves("One.md", "# One\n\nBack.\n");
    assert_eq!(shore.acts_in(), [Act::Bring, Act::Rest]);
    assert_eq!(shore.docs().len(), 2);
}

#[test]
fn a_document_deleted_in_tisty_does_not_come_back_though_the_book_is_lost() {
    for purged in [false, true] {
        let shore = Shore::new();
        shore.leaves("One.md", "# One\n");
        shore.goes_in();
        let id = shore.docs()[0].id;
        shore.commits(Op::DocTrash { id, with: None });
        if purged {
            let thrown = held(&shore.session).state.trash[&id].at;
            shore.commits(Op::DocPurge { id, thrown });
        }
        let quiet = || {
            assert_eq!(shore.acts_in(), []);
            assert!(shore.docs().is_empty(), "purged: {purged}");
        };
        quiet();
        shore.leaves("One.md", "# One\n\nMore.\n");
        quiet();
        std::fs::remove_file(shore.home().join(BOOK)).unwrap();
        shore.lands(Some(shore.folder));
        quiet();
        assert_eq!(shore.says("One.md").unwrap(), "# One\n\nMore.\n");
    }
}

#[test]
fn with_the_book_lost_nothing_comes_twice_and_what_differs_waits() {
    let shore = Shore::new();
    shore.leaves("One.md", "# One\n");
    shore.leaves("Two.md", "# Two\n");
    shore.goes_in();
    shore.leaves("Two.md", "# Two\n\nMore.\n");
    std::fs::remove_file(shore.home().join(BOOK)).unwrap();
    shore.lands(Some(shore.folder));
    assert_eq!(shore.acts_in(), [Act::Note, Act::Wait(Why::Stranger)]);
    assert_eq!(shore.bodies(), ["# One\n", "# Two\n"]);
    shore.leaves("One.md", "# One\n\nMore.\n");
    assert_eq!(shore.acts_in(), [Act::Bring, Act::Wait(Why::Stranger)]);
}

#[test]
fn a_folder_two_computers_share_is_not_brought_twice() {
    let shore = Shore::new();
    let other = DeviceId("dev_other".into());
    shore.commits(Op::DeviceJoin {
        d: other.clone(),
        k: None,
        p: None,
    });
    let theirs = |name: &str, body: &str| {
        let mut now = held(&shore.session);
        let file = docs::create(&now.paths.docs(), &now.config.device_id, body).unwrap();
        let id = born_of(FROM, &other.0, name, None);
        let d = DocAdd {
            file: file.id.clone(),
            order: file.id,
            said: Some(Said::of(body)),
            ..DocAdd::default()
        };
        now.commit(Op::DocAdd { id, d }).unwrap();
        id
    };
    let same = theirs("One.md", "# One\n");
    theirs("Two.md", "# Two\n\nOf the other one.\n");
    shore.leaves("One.md", "# One\n");
    shore.leaves("Two.md", "# Two\n\nOf this one.\n");
    let mut told = shore.goes_in();
    told.stood.sort_by(|a, b| a.at.cmp(&b.at));
    assert_eq!(acts(told), [Act::Note, Act::Bring]);
    assert_eq!(shore.docs().len(), 3);
    shore.leaves("One.md", "# One\n\nMore.\n");
    shore.goes_in();
    assert_eq!(shore.body(same), "# One\n\nMore.\n");
    assert_eq!(shore.docs().len(), 3);
}

#[test]
fn a_key_comes_in_hidden_and_its_file_stays_as_it_is() {
    let shore = Shore::new();
    let key = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
    let words = format!("# Access\n\ntoken = {key}\n");
    shore.leaves("Access.md", &words);
    shore.leaves("conf.json", format!("{{ \"api_key\": \"{key}\" }}\n"));
    let before = shore.outside();
    assert_eq!(shore.acts_in(), [Act::Bring, Act::Bring]);
    let hidden = |shore: &Shore| {
        for body in shore.bodies() {
            assert!(!body.contains(&key), "{body}");
            assert!(
                tisty_core::api::sharing::veiled::holds_a_mark(&body),
                "{body}"
            );
        }
    };
    hidden(&shore);
    assert_eq!(shore.acts_in(), [Act::Rest, Act::Rest], "it settles");
    assert_eq!(shore.outside(), before);
    shore.leaves("Access.md", format!("{words}\nMore.\n"));
    assert_eq!(shore.acts_in(), [Act::Bring, Act::Rest]);
    hidden(&shore);
    let kept = std::fs::read_to_string(shore.home().join(BOOK)).unwrap();
    assert!(!kept.contains(&key));
    let texts = std::fs::read_dir(shore.home().join("texts"));
    assert_eq!(
        texts.into_iter().flatten().count(),
        0,
        "no copy of it is kept"
    );
}

#[test]
fn a_text_of_another_kind_is_a_block_under_its_name() {
    let shore = Shore::new();
    shore.leaves("Data.json", "[\n```\n]\n");
    shore.goes_in();
    let body = &shore.bodies()[0];
    assert_eq!(body, "# Data.json\n\n````json\n[\n```\n]\n````\n");
    assert_eq!(shore.docs()[0].title.as_deref(), Some("Data.json"));
}

#[test]
fn what_is_no_text_too_big_or_not_ended_is_not_brought() {
    let shore = Shore::new();
    shore.leaves("photo.png", [0x89, b'P', 0, 1]);
    shore.leaves("tool.bin", [0x7f, 0, 0, 1]);
    shore.leaves(".hidden/One.md", "# Hidden\n");
    shore.leaves(".env", "A=1\n");
    shore.leaves("Draft.md.tmp", "half\n");
    shore.leaves("Draft.md~", "half\n");
    assert_eq!(shore.acts_in(), []);
    shore.leaves("Big.md", "a line of words\n".repeat(40_000));
    shore.leaves("Huge.txt", "a line of words\n".repeat(200_000));
    shore.leaves("Nothing.md", " \n");
    shore.leaves("Zeros.md", [0; 40]);
    let told = shore.acts_in();
    let waits = [Why::TooBig, Why::TooBig, Why::Emptied, Why::Unfit].map(Act::Wait);
    assert_eq!(told, waits);
    assert!(shore.docs().is_empty());
}

#[test]
fn a_file_still_being_written_is_looked_at_again_soon() {
    let shore = Shore::new();
    shore.leaves("One.md", "# One\n\nHal");
    shore.dated("One.md", SystemTime::now());
    let told = shore.goes_in();
    assert!(told.soon && !told.born);
    assert_eq!(acts(told), [Act::Wait(Why::Moving)]);
    shore.leaves("One.md", "# One\n\nHalf and whole.\n");
    let told = shore.goes_in();
    assert!(!told.soon);
    assert_eq!(shore.bodies(), ["# One\n\nHalf and whole.\n"]);
    shore.leaves("Later.md", "# Later\n");
    shore.dated("Later.md", SystemTime::now() + Duration::from_secs(86_400));
    assert_eq!(shore.acts_in(), [Act::Bring, Act::Rest], "of a clock ahead");
}

#[test]
fn odd_names_come_in_and_none_leads_elsewhere() {
    let shore = Shore::new();
    for name in [
        "Ñandú é.md",
        "日本 語.md",
        "a {title} b.md",
        "x.y.z.md",
        "sin extensión",
    ] {
        shore.leaves(name, format!("# {name}\n"));
    }
    assert_eq!(shore.acts_in(), [Act::Bring; 5]);
    assert_eq!(shore.acts_in(), [Act::Rest; 5]);
    assert_eq!(shore.docs().len(), 5);
}

#[test]
fn past_as_many_files_as_it_brings_it_says_so_and_brings_the_rest_no_more() {
    let shore = Shore::new();
    for n in 0..=MOST_FILES {
        std::fs::write(shore.out.join(format!("{n:05}.md")), "").unwrap();
    }
    let told = shore.goes_in();
    assert_eq!(whys(&told), [Why::TooBig]);
    assert_eq!(told.stood.len(), MOST_FILES);
}

#[test]
fn a_link_to_another_folder_is_not_followed() {
    let apart = tempfile::tempdir().unwrap();
    std::fs::write(apart.path().join("One.md"), "# Secret\n").unwrap();
    let shore = Shore::new();
    if !link(apart.path(), &shore.out.join("link")) {
        return;
    }
    assert_eq!(shore.acts_in(), []);
    let deep = Shore::of(brings("deep"));
    deep.leaves("deep/One.md", "# One\n");
    deep.goes_in();
    std::fs::remove_dir_all(deep.out.join("deep")).unwrap();
    assert!(link(apart.path(), &deep.out.join("deep")));
    let told = deep.goes_in();
    assert_eq!(whys(&told), [Why::Linked]);
    assert_eq!(acts(told), [Act::Wait(Why::Linked)]);
    assert_eq!(deep.bodies(), ["# One\n"]);
}

#[test]
fn only_what_is_in_the_folder_it_named_comes() {
    let shore = Shore::of(brings("deep/er"));
    shore.leaves("Out.md", "# Out\n");
    shore.leaves("deep/Out.md", "# Out\n");
    shore.leaves("deep/er/In.md", "# In\n");
    assert_eq!(shore.acts_in(), [Act::Bring]);
    assert_eq!(shore.bodies(), ["# In\n"]);
    let one = Shore::of(brings("deep/er/In.md"));
    one.leaves("deep/er/In.md", "# In\n");
    one.leaves("deep/er/Out.md", "# Out\n");
    assert_eq!(one.acts_in(), [Act::Bring]);
}

#[test]
fn a_header_that_makes_it_something_else_keeps_it_out() {
    let shore = Shore::new();
    let headed = |name: &str, said: &str| shore.leaves(name, format!("---\n{said}\n---\n\n# It\n"));
    headed("Day.md", "diary: on");
    headed("Ideas.md", "brainstorm: on");
    headed("Mine.md", "kind: one-example/board");
    headed("Theirs.md", "kind: other-example/board");
    headed("Tied.md", &format!("with_task: {}", Ulid::generate()));
    headed("Twin.md", "translationKey: guide");
    assert_eq!(shore.acts_in(), [Act::Wait(Why::Barred); 6]);
    assert!(shore.docs().is_empty());
    headed("Cake.md", "kind: recipe");
    assert!(shore.acts_in().contains(&Act::Bring));
    assert_eq!(shore.docs().len(), 1);
    headed("Cake.md", &format!("with_task: {}", Ulid::generate()));
    assert!(!shore.acts_in().contains(&Act::Bring), "nor later");
}

fn shaped() -> Union {
    Union {
        shaped: Some(Cut::Lines),
        ..brings("")
    }
}

#[test]
fn a_new_file_only_its_plugin_reads_becomes_a_document_and_goes_on_with_it() {
    let shore = Shore::of(shaped());
    let (first, second) = ("# One\n\nFirst.\n", "# One\n\nFirst.\nSecond.\n");
    shore.leaves("one.jsonl", in_file(first));
    let told = shore.goes_in();
    assert!(told.again && !told.born);
    assert_eq!(acts(told), [Act::Wait(Why::Moving)]);
    assert!(shore.docs().is_empty());
    let told = shore.goes_in();
    assert!(told.born && !told.again);
    assert_eq!(acts(told), [Act::Bring]);
    assert_eq!(shore.bodies(), [first]);
    assert_eq!(shore.acts_in(), [Act::Rest]);

    shore.leaves("one.jsonl", in_file(second));
    let before = shore.outside();
    shore.goes_in();
    assert_eq!(shore.acts_in(), [Act::Bring]);
    assert_eq!(shore.bodies(), [second]);
    assert_eq!(shore.acts_in(), [Act::Rest]);
    assert_eq!(shore.outside(), before, "nothing goes out");
}

#[test]
fn the_password_of_a_new_file_its_plugin_reads_comes_covered_and_is_remembered() {
    let shore = Shore::of(shaped());
    let key = "ghp_1234567890abcdefghijklmnopqrstuvwx";
    shore.leaves("one.jsonl", in_file(&format!("# One\n\n{key}\n")));
    shore.goes_in();
    assert_eq!(shore.acts_in(), [Act::Bring]);
    assert!(!shore.bodies()[0].contains(key));
    assert_eq!(shore.acts_in(), [Act::Rest]);
    let kept = std::fs::read_to_string(shore.home().join(BOOK)).unwrap();
    assert!(kept.contains("\"hid\":1"), "{kept}");
}

#[test]
fn a_long_conversation_comes_in_by_pieces_without_what_is_not_said_in_it() {
    let shore = Shore::of(shaped());
    let noise = format!("tool {}\n", "a".repeat(994)).repeat(4_000);
    shore.leaves("one.jsonl", format!("> Hi\n{noise}> Bye\n"));
    shore.goes_in();
    assert!(shore.shapes.borrow().len() > 4);
    assert_eq!(shore.acts_in(), [Act::Bring]);
    assert_eq!(shore.bodies(), ["Hi\nBye\n"]);
    assert_eq!(shore.acts_in(), [Act::Rest]);
}

#[test]
fn what_connects_a_program_or_is_being_written_is_never_shown_to_its_plugin() {
    let shore = Shore::of(shaped());
    shore.leaves(
        "other.json",
        "{ \"mcpServers\": { \"one\": { \"command\": \"run-it\" } } }\n",
    );
    assert_eq!(shore.acts_in(), [Act::Wait(Why::Connects)]);
    shore.writes("one.jsonl", "> Hi\n");
    let told = shore.goes_in();
    assert!(told.soon && !told.again);
    assert!(shore.shapes.borrow().is_empty());
    assert!(shore.docs().is_empty());
}

#[test]
fn with_the_book_lost_what_its_plugin_reads_is_told_to_be_the_same_and_comes_once() {
    let shore = Shore::of(shaped());
    shore.leaves("one.jsonl", in_file("# One\n"));
    shore.goes_in();
    shore.goes_in();
    std::fs::remove_file(shore.home().join(BOOK)).unwrap();
    shore.lands(Some(shore.folder));
    assert_eq!(shore.acts_in(), [Act::Wait(Why::Stranger)]);
    assert_eq!(shore.acts_in(), [Act::Note]);
    assert_eq!(shore.bodies(), ["# One\n"]);
}

#[test]
fn what_connects_a_program_to_an_agent_never_comes_in() {
    let shore = Shore::new();
    let servers = "{ \"mcpServers\": { \"one\": { \"command\": \"run-it\" } } }\n";
    shore.leaves("mcp.json", servers);
    shore.leaves("other.json", servers);
    let wide = servers.encode_utf16().flat_map(u16::to_le_bytes);
    shore.leaves(
        "wide.json",
        [0xff, 0xfe].into_iter().chain(wide).collect::<Vec<u8>>(),
    );
    assert_eq!(shore.acts_in(), [Act::Wait(Why::Connects); 3]);
    assert!(shore.docs().is_empty());
}

#[test]
fn nothing_comes_without_each_yes_it_takes() {
    let shore = Shore::new();
    shore.leaves("One.md", "# One\n");
    let none = |told: Told, why: Why| {
        assert_eq!((acts(told), shore.docs().len()), (vec![Act::Wait(why)], 0));
    };
    let held_back = |told: Told| {
        assert_eq!((whys(&told), told.stood.len()), (vec![Why::Unagreed], 0));
        assert!(shore.docs().is_empty());
    };
    let without = |all: &'static [&'static str]| {
        shore.round_with(&move |one| Some(holding(&one.plugin, all)))
    };
    held_back(without(&["docs.read", "files.read", "mirror.out"]));
    shore.gives_for(&whose(), &shore.out, OUT_ALONE);
    held_back(shore.goes_in());
    shore.gives_for(&whose(), &shore.out, IN_ALONE);
    shore.chooses(None);
    none(shore.goes_in(), Why::Moving);
    shore.chooses(Some(Lands {
        folder: Some(Ulid::generate()),
    }));
    held_back(shore.goes_in());
    shore.chooses(Some(Lands {
        folder: Some(shore.folder),
    }));
    let elsewhere = Ulid::generate();
    held_back(shore.round_with(&|one| Some(narrowed(one, elsewhere))));
    assert_eq!(
        acts(shore.round_with(&|one| Some(narrowed(one, shore.folder)))),
        [Act::Bring]
    );
}

fn narrowed(whose: &Whose, folder: FolderId) -> Installed {
    let within = json!([{
        "id": "mirror.in", "required": false, "reach": { "folder": folder.to_string() },
    }]);
    let record = json!({
        "id": whose.plugin, "name": "One", "version": "1.0.0", "api": "1.1.0", "print": "abc",
        "provenance": "reviewed", "declared": within, "granted": within,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

#[test]
fn taken_back_or_paused_it_stops_and_touches_neither_side() {
    let shore = Shore::new();
    shore.leaves("One.md", "# One\n");
    shore.goes_in();
    shore.leaves("One.md", "# One\n\nMore.\n");
    shore.leaves("Two.md", "# Two\n");
    let before = shore.outside();
    let still = || {
        assert_eq!(shore.bodies(), ["# One\n"]);
        assert_eq!(shore.outside(), before);
    };
    let told = shore.round_with(&|one| Some(holding(&one.plugin, &["docs.read"])));
    assert_eq!(whys(&told), [Why::Unagreed]);
    still();
    shore.round_with(&|_| None);
    still();
    let pause = |on| {
        let what = Pause {
            mirror: mirror_of(&whose(), "notes"),
            doc: None,
            place: None,
        };
        shore.book(|book| book.pause_aside(what, on));
    };
    pause(true);
    assert_eq!(shore.acts_in(), [Act::Wait(Why::Paused); 2]);
    still();
    pause(false);
    assert_eq!(shore.acts_in(), [Act::Bring; 2]);
    assert_eq!(shore.outside(), before);
}

#[test]
fn it_stops_between_the_look_and_the_words_when_a_yes_is_taken_back() {
    let shore = Shore::new();
    shore.leaves("One.md", "# One\n");
    let seen = Cell::new(0);
    let told = shore.round_with(&|one| {
        seen.set(seen.get() + 1);
        (seen.get() < 3).then(|| only_in(one))
    });
    assert_eq!(acts(told), [Act::Wait(Why::Off)]);
    assert!(shore.docs().is_empty());
}

#[test]
fn asked_each_time_it_brings_nothing_by_itself() {
    let mut union = brings("");
    union.asks.back = true;
    let shore = Shore::of(union);
    shore.leaves("One.md", "# One\n");
    assert_eq!(shore.acts_in(), [Act::Wait(Why::Asks)]);
    assert!(shore.docs().is_empty());
}

#[test]
fn letting_it_go_takes_none_of_its_files() {
    let shore = Shore::new();
    shore.leaves("One.md", "# One\n");
    shore.goes_in();
    let before = shore.outside();
    let what = Pause {
        mirror: mirror_of(&whose(), "notes"),
        doc: None,
        place: None,
    };
    let roots = BTreeMap::from([(FROM.to_owned(), shore.shown())]);
    let told =
        mirror::let_go(&shore.home(), MACHINE, &[(what, true)], &roots, &|_| Ok(())).unwrap();
    assert_eq!(told, []);
    shore.sets(None);
    let ran = shore.ran(&|one| Some(only_in(one)), &|_, _| BTreeSet::new(), &|_| ());
    assert!(matches!(ran, Ran::Nothing));
    assert_eq!(shore.outside(), before);
    assert_eq!(shore.bodies(), ["# One\n"]);
}

#[test]
fn a_file_another_mirror_keeps_is_left_to_it() {
    let shore = Shore::new();
    let other = Whose {
        plugin: "two.example".into(),
        loose: false,
    };
    let both = holding(&other.plugin, &["docs.read", "mirror.out", "mirror.in"]);
    let id = shore.doc("# Theirs\n");
    shore.gives_for(&other, &shore.out, BOTH);
    let out = Union {
        ways: OUT_ALONE,
        ..shore.union()
    };
    shore.sets_of(&other, Some(out));
    shore.lands_of(Some(Lands::default()));
    let round = || {
        shore.round_with(&|one| match *one == other {
            true => Some(both.clone()),
            false => Some(only_in(one)),
        })
    };
    assert_eq!(acts(round()), [Act::Write]);
    shore.dated("Theirs.md", SystemTime::now() - Duration::from_secs(60));
    assert_eq!(acts(round()), [Act::Rest]);
    assert_eq!(
        shore.docs().iter().map(|one| one.id).collect::<Vec<_>>(),
        [id]
    );
}

#[test]
fn a_place_that_leads_elsewhere_brings_what_is_there_and_not_again_what_only_moved() {
    let shore = Shore::new();
    shore.leaves("Read.md", "# Of the first\n");
    shore.leaves("Same.md", "# Same\n");
    shore.goes_in();
    let next = shore.out.join("next");
    shore.leaves("next/Read.md", "# Of the second\n");
    shore.leaves("next/Same.md", "# Same\n");
    shore.gives(&whose(), &next);
    shore.lands(Some(shore.folder));
    shore.goes_in();
    let all = ["# Of the first\n", "# Of the second\n", "# Same\n"];
    assert_eq!(shore.bodies(), all);
    assert_eq!(shore.acts_in(), [Act::Rest; 2]);
    assert_eq!(shore.bodies(), all);
}

#[test]
fn a_mirror_that_goes_out_never_takes_a_file_that_came_in_for_its_own() {
    let shore = Shore::new();
    shore.leaves("Trip.md", "# Trip\n\nThe original.\n");
    shore.goes_in();
    let id = shore.docs()[0].id;
    shore.commits(Op::DocTrash { id, with: None });
    shore.doc("# Trip\n\nAnother one.\n");
    let other = Whose {
        plugin: "two.example".into(),
        loose: false,
    };
    shore.gives_for(&other, &shore.out, BOTH);
    let ways = OUT_ALONE;
    shore.sets_of(
        &other,
        Some(Union {
            ways,
            ..shore.union()
        }),
    );
    shore.lands_of(Some(Lands::default()));
    let both = |one: &Whose| {
        Some(match *one == other {
            true => every_way(one),
            false => only_in(one),
        })
    };
    assert_eq!(acts(shore.round_with(&both)), [Act::Wait(Why::Stranger)]);
    assert_eq!(shore.says("Trip.md").unwrap(), "# Trip\n\nThe original.\n");
    shore.commits(Op::DocRestore { id });
    shore.leaves("Trip.md", "# Trip\n\nIt goes on.\n");
    let told = shore.round_with(&both);
    let out = mirror_of(&other, "notes");
    assert!(told.held.iter().all(|one| one.mirror == out));
    assert_eq!(whys(&told), [Why::Two; 2], "both of the one that goes out");
    assert_eq!(acts(told), [Act::Bring]);
    assert_eq!(shore.body(id), "# Trip\n\nIt goes on.\n");
}

#[test]
fn a_file_with_another_name_is_the_same_document_and_one_deleted_stays_so() {
    let shore = Shore::new();
    shore.leaves("One.md", "# One\n");
    shore.leaves("Two.md", "# Two\n");
    shore.goes_in();
    let (one, two) = (shore.docs()[0].id, shore.docs()[1].id);
    shore.commits(Op::DocTrash {
        id: two,
        with: None,
    });
    let moves = |from: &str, to: &str| {
        std::fs::create_dir_all(shore.out.join(to).parent().unwrap()).unwrap();
        std::fs::rename(shore.out.join(from), shore.out.join(to)).unwrap();
    };
    moves("One.md", "deep/Uno.md");
    moves("Two.md", "Dos.md");
    assert_eq!(shore.acts_in(), [Act::Note]);
    assert_eq!(shore.acts_in(), [Act::Rest]);
    shore.leaves("deep/Uno.md", "# One\n\nMore.\n");
    assert_eq!(shore.acts_in(), [Act::Bring]);
    let ids: Vec<_> = shore.docs().iter().map(|one| one.id).collect();
    assert_eq!(ids, [one]);
    assert_eq!(shore.body(one), "# One\n\nMore.\n");
}

#[test]
fn the_folder_is_listened_to_though_it_is_empty() {
    let shore = Shore::of(brings("deep"));
    std::fs::create_dir(shore.out.join("deep")).unwrap();
    let told = shore.goes_in();
    let root = shore.shown();
    assert_eq!(
        told.open,
        BTreeMap::from([(root.clone(), vec![root.join("deep")])])
    );
}

// From here on, a folder of Tisty kept both ways, where a new file becomes a document of that same folder.

const WHERE: &str = "{where}/{name}.md";

fn bears(at: &str) -> Shore {
    let shore = Shore(Room::new(BOTH));
    let mut union = shore.union();
    union.to[0].at = at.into();
    union.comes = true;
    shore.sets(Some(union));
    shore.agree();
    shore
}

fn said(name: &str) -> String {
    format!("---\nwhere: ana\nname: {name}\n---\n# {name}\n")
}

fn quiet(shore: &Shore) {
    let (docs, before) = (shore.bodies(), shore.outside());
    for _ in 0..2 {
        let told = shore.round();
        assert!(!told.born);
        let still = |act: &Act| matches!(act, Act::Rest | Act::Wait(_));
        let acts = acts(told);
        assert!(acts.iter().all(still), "{acts:?}");
        assert_eq!(shore.bodies(), docs);
        assert_eq!(shore.outside(), before);
    }
}

#[test]
fn a_new_file_is_born_once_in_the_folder_of_the_mirror_and_goes_both_ways_from_then_on() {
    let shore = bears(WHERE);
    shore.leaves("ana/One.md", said("One"));
    let before = shore.outside();
    let told = shore.round();
    assert!(told.born);
    assert_eq!(acts(told), [Act::Bring]);
    assert_eq!(shore.outside(), before);
    let all = shore.docs();
    assert_eq!((all.len(), all[0].folder), (1, Some(shore.folder)));
    quiet(&shore);

    let mine = format!("{}\nMine.\n", said("One"));
    shore.types(all[0].id, &mine);
    assert_eq!(shore.acts(), [Act::Write]);
    assert_eq!(shore.says("ana/One.md").unwrap(), mine);
    let theirs = format!("{mine}\nTheirs.\n");
    shore.leaves("ana/One.md", &theirs);
    assert_eq!(shore.acts(), [Act::Bring]);
    assert_eq!(shore.bodies(), [theirs]);
    quiet(&shore);
}

#[test]
fn whatever_way_a_file_ends_its_lines_or_itself_it_is_left_as_it_was() {
    let shore = bears(WHERE);
    let one = said("One");
    shore.leaves("ana/One.md", one.trim_end());
    shore.leaves("ana/Two.md", said("Two").replace('\n', "\r\n"));
    shore.leaves("ana/Three.md", format!("\u{feff}{}", said("Three")));
    let before = shore.outside();
    assert_eq!(shore.acts(), [Act::Bring; 3]);
    assert_eq!(shore.outside(), before);
    quiet(&shore);
    assert_eq!(shore.outside(), before);
    assert_eq!(shore.docs().len(), 3);
}

#[test]
fn a_document_taken_away_in_tisty_does_not_come_back_and_its_file_is_the_persons() {
    for purged in [false, true] {
        let shore = bears(WHERE);
        shore.leaves("ana/One.md", said("One"));
        shore.round();
        let id = shore.docs()[0].id;
        shore.commits(Op::DocTrash { id, with: None });
        if purged {
            let thrown = held(&shore.session).state.trash[&id].at;
            shore.commits(Op::DocPurge { id, thrown });
        }
        let before = shore.outside();
        for _ in 0..2 {
            assert!(!shore.round().born, "{purged}");
            assert_eq!((shore.docs().len(), shore.outside()), (0, before.clone()));
        }
        shore.leaves("ana/One.md", said("One") + "More.\n");
        assert!(!shore.round().born, "{purged}");
        assert!(shore.docs().is_empty());
        assert_eq!(shore.says("ana/One.md").unwrap(), said("One") + "More.\n");
    }
}

#[test]
fn where_a_document_of_tisty_went_is_said_once_to_every_computer() {
    let shore = bears("{title}.md");
    let id = shore.doc("# One\n");
    let said = || {
        let now = held(&shore.session);
        let by = &now.state.mirrors().next().unwrap().whose.clone();
        let all = now
            .state
            .plugin_data
            .drawer(by, FILED)
            .into_iter()
            .flatten();
        let keys: Vec<String> = all.map(|(slot, _)| slot.key.clone()).collect();
        (keys, now.writes())
    };
    assert_eq!(shore.acts(), [Act::Write]);
    let (keys, writes) = said();
    assert_eq!(keys.len(), 1);
    assert!(keys[0].ends_with(&format!(".{id}")) && !keys[0].contains("One"));
    assert_eq!(shore.acts(), [Act::Rest]);
    assert_eq!(said(), (keys, writes));
}

#[test]
fn a_document_taken_away_as_the_round_goes_is_not_made_nor_written() {
    let shore = bears(WHERE);
    shore.leaves("ana/One.md", said("One"));
    shore.round();
    let id = shore.docs()[0].id;
    let theirs = said("One") + "Theirs.\n";
    shore.leaves("ana/One.md", &theirs);
    let told = shore.round_as(2, || shore.commits(Op::DocTrash { id, with: None }));
    assert!(!told.born);
    assert!(shore.docs().is_empty());
    assert_eq!(shore.says("ana/One.md").unwrap(), theirs);
}

#[test]
fn a_document_that_was_there_already_is_judged_by_what_the_plugin_reaches() {
    let shore = bears("{title}.md");
    let id = shore.doc("# One\n");
    assert_eq!(shore.acts(), [Act::Write]);
    shore.leaves("One.md", "# One\n\nTheirs.\n");
    assert_eq!(shore.acts(), [Act::Bring]);
    assert_eq!(shore.body(id), "# One\n\nTheirs.\n");
    assert_eq!(shore.docs().len(), 1);
}

#[test]
fn each_permission_taken_back_stops_its_part_alone() {
    let shore = bears(WHERE);
    shore.leaves("ana/One.md", said("One"));
    shore.round();
    let id = shore.docs()[0].id;
    let mine = said("One") + "Mine.\n";

    shore.leaves("ana/Two.md", said("Two"));
    shore.types(id, &mine);
    for in_the_place in [false, true] {
        with_no(&shore, false, in_the_place);
        assert_eq!(shore.docs().len(), 1, "{in_the_place}");
    }
    assert_eq!(shore.says("ana/One.md").unwrap(), mine);
    assert_eq!(shore.says("ana/Two.md").unwrap(), said("Two"));

    let more = said("One") + "More.\n";
    shore.types(id, &more);
    for in_the_place in [false, true] {
        with_no(&shore, true, in_the_place);
        assert_eq!(shore.says("ana/One.md").unwrap(), mine, "{in_the_place}");
    }
    assert_eq!(shore.docs().len(), 2);
    assert_eq!(shore.says("ana/Two.md").unwrap(), said("Two"));
}

#[test]
fn a_file_for_another_folder_waits_and_one_with_a_password_comes_with_it_covered() {
    let shore = bears(WHERE);
    shore.leaves("ana/One.md", said("Another"));
    let key = format!("{}token = ghp_{}\n", said("Two"), "a1B2".repeat(9));
    shore.leaves("ana/Two.md", key);
    let before = shore.outside();
    let told = shore.round();
    assert!(told.born);
    assert!(told.held.iter().any(|one| one.why == Why::Astray));
    let [body] = &shore.bodies()[..] else {
        panic!()
    };
    assert!(
        body.contains("token = ") && !body.contains("ghp_"),
        "{body}"
    );
    assert_eq!(shore.outside(), before);
}

#[path = "unborn_test.rs"]
mod unborn;
