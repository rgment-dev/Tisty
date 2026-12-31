use jiff::Timestamp;
use tisty_core::Op;
use tisty_core::api::documents::awaiting;
use tisty_core::api::programs::held_drafts::{Base, By, Holding, To, WhenClosed};
use tisty_core::event::DocAdd;
use ulid::Ulid;

use super::*;

const PLUGIN: &str = "acme.tidy";

struct Room {
    session: Session,
    _tmp: tempfile::TempDir,
}

fn room() -> Room {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    Room {
        session: Session::at(paths).unwrap(),
        _tmp: tmp,
    }
}

impl Room {
    fn doc(&mut self, file: &str, title: Option<&str>) {
        let d = DocAdd {
            step_of: None,
            wrote: None,
            guest: false,
            sown: false,
            made: None,
            by: None,
            said: None,
            file: file.to_owned(),
            order: file.to_owned(),
            folder: None,
            page_of: None,
            task_of: None,
            edited: None,
            born_open: false,
        };
        let id = Ulid::generate();
        self.session.commit(Op::DocAdd { id, d }).unwrap();
        let state = std::sync::Arc::make_mut(&mut self.session.state);
        let mut docs = state.docs.values_mut();
        docs.find(|one| one.file == file).unwrap().title = title.map(str::to_owned);
    }

    fn holds(&self, key: &str, to: To, text: &str) -> String {
        let base = Base::of("before");
        let said = Holding {
            draft: None,
            to: &to,
            text,
            print: None,
            base: (!to.is_new()).then_some(&base),
            closed: WhenClosed::Save,
            whole: false,
            by: By::default(),
        };
        let held = HeldDrafts::at(&self.session.paths);
        let held = held.hold(key, "page", said, Timestamp::now()).unwrap();
        held.draft.id
    }

    /// As the person removes it, with its name of then.
    fn removes(&self, id: &str, name: &str) {
        let texts = drafts::held_by(&self.session.paths, id).unwrap();
        drafts::left_behind(&self.session.paths.private(), id);
        called(&self.session.paths, texts, name);
    }

    fn told(&self) -> Vec<(String, &'static str, Option<String>, String)> {
        let all = all(&self.session.paths, &self.session.state).unwrap();
        let mut all: Vec<_> = all
            .into_iter()
            .map(|one| (one.plugin, one.to, one.title, one.text))
            .collect();
        all.sort_by(|one, other| one.3.cmp(&other.3));
        all
    }
}

fn doc(file: &str) -> To {
    To::Doc {
        doc: file.to_owned(),
    }
}

fn new() -> To {
    To::New {
        kind: "diary".to_owned(),
        title: None,
        note: false,
        fields: Default::default(),
    }
}

#[test]
fn what_a_removed_plugin_left_says_where_it_was_going_and_whose_it_was() {
    let mut room = room();
    room.doc("trip.md", Some("Trip"));
    room.doc("bare.md", None);
    room.holds(PLUGIN, doc("trip.md"), "a");
    room.holds("acme.tidy~loose", doc("bare.md"), "b");
    room.holds(PLUGIN, doc("gone.md"), "c");
    room.holds(PLUGIN, new(), "d");
    room.holds("other", new(), "not left");
    assert!(room.told().is_empty());

    assert_eq!(
        drafts::held_by(&room.session.paths, PLUGIN).unwrap().len(),
        4
    );
    room.removes(PLUGIN, "Tidy");
    let row = |to, title: Option<&str>, text: &str| {
        let title = title.map(str::to_owned);
        ("Tidy".to_owned(), to, title, text.to_owned())
    };
    assert_eq!(
        room.told(),
        [
            row("doc", Some("Trip"), "a"),
            row("doc", Some(""), "b"),
            row("doc", None, "c"),
            row("new", None, "d"),
        ]
    );
}

#[test]
fn another_plugin_of_that_id_never_gives_its_name_to_what_the_first_left() {
    let room = room();
    room.holds(PLUGIN, new(), "first");
    room.removes(PLUGIN, "Tidy");
    room.holds("acme.tidy~loose", new(), "second");
    room.removes(PLUGIN, "Impostor");
    room.holds("acme.tidy~loose", new(), "third");
    drafts::left_behind(&room.session.paths.private(), PLUGIN);
    let told = room.told();
    let names: Vec<_> = told.iter().map(|one| (one.0.as_str(), &*one.3)).collect();
    assert_eq!(
        names,
        [("Tidy", "first"), ("Impostor", "second"), (PLUGIN, "third")]
    );
}

#[test]
fn only_what_the_person_lets_go_of_goes() {
    let room = room();
    let paths = &room.session.paths;
    let first = room.holds(PLUGIN, new(), "a");
    room.holds(PLUGIN, new(), "b");
    room.holds(PLUGIN, new(), "c");
    room.removes(PLUGIN, "Tidy");
    let held = room.holds("other", new(), "still held");

    assert!(let_go(paths, vec![held.clone()]).is_ok());
    assert_eq!(drafts::held_by(paths, "other").unwrap(), [held]);
    assert!(let_go(paths, vec!["../other".to_owned()]).is_err());
    assert_eq!(room.told().len(), 3);

    let_go(paths, vec![first.clone()]).unwrap();
    let_go(paths, vec![first]).unwrap();
    assert_eq!(room.told().len(), 2);
    let rest = all(paths, &room.session.state).unwrap();
    let_go(paths, rest.into_iter().map(|one| one.id).collect()).unwrap();
    assert!(room.told().is_empty());
    assert!(names(&names_at(paths)).is_empty());
    assert_eq!(drafts::held_by(paths, "other").unwrap().len(), 1);
}

#[test]
fn before_it_goes_only_what_that_plugin_named_holds_and_proposed_is_counted() {
    let room = room();
    let paths = &room.session.paths;
    std::fs::create_dir_all(paths.docs()).unwrap();
    let device = &room.session.config.device_id;
    let doc = tisty_core::docs::create(&paths.docs(), device, "zero")
        .unwrap()
        .id;
    let keep = |body: &str, by: &str, name: Option<&str>| {
        tisty_core::docs::write(&paths.docs(), &doc, body).unwrap();
        let ask = named::Asked {
            by,
            name,
            version: None,
            at: Timestamp::now(),
            room: u64::MAX,
            blind: false,
        };
        let kept = named::keep(&paths.docs(), paths.data(), &doc, &ask);
        assert!(matches!(kept.unwrap(), named::Kept::As(_)));
    };
    keep("one", PLUGIN, Some("Draft"));
    keep("two", PLUGIN, Some("Final"));
    keep("three", PLUGIN, None);
    keep("four", "other", Some("Theirs"));
    room.holds(PLUGIN, new(), "a");

    let whose = |plugin: &str, loose| Whose {
        plugin: plugin.to_owned(),
        loose,
    };
    let propose = |plugin: &str, loose, text: &str| {
        let asked = awaiting::Asked {
            by: &whose(plugin, loose),
            of: None,
            text,
            now: None,
            read: None,
            why: None,
            at: Timestamp::now(),
            through: None,
            taken: None,
            instead: None,
        };
        let said = Shelf::of(paths).propose(&asked).unwrap();
        assert!(matches!(said, awaiting::Proposed::As(_)));
    };
    propose(PLUGIN, false, "# One\n");
    propose(PLUGIN, false, "# Two\n");
    propose(PLUGIN, true, "# By hand\n");
    propose("other", false, "# Theirs\n");

    let leave = |plugin: &str| {
        let asked = awaiting::Calling {
            by: &whose(plugin, false),
            method: "docs.move",
            args: "{}",
            docs: &BTreeMap::from([(ulid::Ulid::generate(), String::new())]),
            folder: None,
            title: "Style",
            at: Timestamp::now(),
        };
        let said = Shelf::of(paths).leave(&asked).unwrap();
        assert!(matches!(said, awaiting::Proposed::As(_)));
    };
    leave(PLUGIN);

    let said = |versions, unsaved, proposed, calls| Staying {
        versions,
        unsaved,
        proposed,
        calls,
    };
    let of = |plugin, loose| staying(paths, &whose(plugin, loose)).unwrap();
    assert_eq!(of(PLUGIN, false), said(2, 1, 2, 1));
    assert_eq!(of(PLUGIN, true), said(2, 1, 1, 0));
    assert_eq!(of("other", false), said(1, 0, 1, 0));
    assert_eq!(of("acme.none", false), said(0, 0, 0, 0));
}
