use super::*;
use crate::attach::{HELD_UP_TO, keep};
use crate::event::{DeviceId, Held};
use crate::{Op, Store};

struct Room {
    tmp: tempfile::TempDir,
    store: Store,
}

impl Room {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::open(tmp.path().join("store"), DeviceId("dev_a".into())).unwrap();
        Self { tmp, store }
    }

    fn root(&self) -> &Path {
        self.tmp.path()
    }

    fn state(&self) -> State {
        State::replay(&crate::store::read_all(self.tmp.path().join("store")).unwrap())
    }

    fn told(&mut self, kept: &Kept, by: Option<&str>) {
        let was = self
            .store
            .speaks_through(by.map(crate::agent::through_plugin));
        let d = Held::of(kept.at.clone(), kept.sha256.clone(), kept.bytes);
        self.store.append(Op::AttachKept { d }).unwrap();
        self.store.speaks_through(was);
    }

    fn persons(&mut self, name: &str, words: &str) -> Kept {
        let at = self.root().join(name);
        std::fs::write(&at, words).unwrap();
        let kept = keep(&at, self.root(), HELD_UP_TO).unwrap();
        self.told(&kept, None);
        kept
    }

    fn brings(&mut self, by: &str, name: &str, words: &str) -> Brought {
        let state = self.state();
        let own = |at: &str| state.brought.get(at).is_some_and(|one| one.plugin == by);
        let brought = bring(words.as_bytes(), name, self.root(), &state, &own).unwrap();
        if brought.new {
            self.told(&brought.kept, Some(by));
        }
        brought
    }
}

#[test]
fn what_the_person_has_is_never_told_by_what_is_brought() {
    let mut with = Room::new();
    let had = with.persons("list.txt", "Bread");
    let mut without = Room::new();
    let one = with.brings("album", "list.txt", "Bread");
    let other = without.brings("album", "list.txt", "Bread");
    assert_eq!(one, other);
    assert!(one.new && one.kept.at != had.at);
    let state = with.state();
    assert_eq!(state.brought.get(&one.kept.at).unwrap().plugin, "album");
    assert!(!state.brought.contains_key(&had.at));
}

#[test]
fn what_it_brought_before_is_not_kept_twice() {
    let mut room = Room::new();
    let first = room.brings("album", "list.txt", "Bread");
    let again = room.brings("album", "other.txt", "Bread");
    assert!(!again.new && again.kept == first.kept);
    // Freed here, and still in Tisty: it goes back under the name it had.
    std::fs::remove_file(room.root().join(&first.kept.at)).unwrap();
    let back = room.brings("album", "list.txt", "Bread");
    assert!(!back.new && room.root().join(&back.kept.at).is_file());

    let another = room.brings("board", "list.txt", "Bread");
    assert!(another.new && another.kept.at != first.kept.at);
    let left: Vec<_> = std::fs::read_dir(room.root().join(SHED)).unwrap().collect();
    assert_eq!(left.len(), 2);
}

#[test]
fn any_name_is_kept_as_one_of_tisty() {
    let mut room = Room::new();
    let long = "word ".repeat(60);
    for (nth, name) in [
        "CON.txt",
        "a:b.TXT",
        "..",
        ".env",
        "..\\..\\out.txt",
        "photo.jpg\u{202e}gnp.exe",
        "no ending",
        &long,
        &"\u{130}".repeat(60),
    ]
    .iter()
    .enumerate()
    {
        for by in ["one", "two", "three"] {
            let words = format!("words {nth}");
            let one = room.brings(by, name, &words).kept;
            assert_eq!(crate::attach::canonical(&one.at).unwrap(), one.at, "{name}");
            let at = room.root().join(&one.at);
            assert_eq!(std::fs::read_to_string(at).unwrap(), words, "{name}");
        }
    }
    assert_eq!(room.state().brought.len(), 27);
}

#[test]
fn a_name_let_go_of_is_not_used_again() {
    let mut room = Room::new();
    let first = room.brings("album", "list.txt", "Bread").kept;
    crate::attach::set_aside(room.root(), &first.at, 0).unwrap();
    let d = first.at.clone();
    room.store
        .append(Op::AttachRetire { d, why: None })
        .unwrap();
    assert!(room.state().brought.is_empty());
    let again = room.brings("album", "list.txt", "Bread");
    assert!(again.new && again.kept.at != first.at);
}
