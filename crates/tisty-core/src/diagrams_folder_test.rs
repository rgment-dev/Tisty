use super::*;
use crate::event::{DocAdd, Filed, FolderAdd, Name};
use crate::model::DocId;
use ulid::Ulid;

const HOME: &str = "Diagramas";

struct Told {
    events: Vec<Event>,
    now: jiff::Timestamp,
}

impl Told {
    fn new() -> Self {
        Self {
            events: Vec::new(),
            now: "2026-12-01T10:00:00Z".parse().unwrap(),
        }
    }

    fn later(&mut self, seconds: i64) -> &mut Self {
        self.now += SignedDuration::from_secs(seconds);
        self
    }

    fn by(&mut self, device: &str, op: Op) -> &mut Event {
        self.now += SignedDuration::from_millis(40);
        let event = Event::new(DeviceId(device.into()), self.now, op);
        self.events.push(event);
        self.events.last_mut().unwrap()
    }

    fn folder(&mut self, device: &str, name: &str, look: Option<(&str, &str)>) -> FolderId {
        let id = Ulid::generate();
        let d = FolderAdd {
            name: name.into(),
            order: "a0".into(),
            parent: None,
            icon: look.map(|(icon, _)| icon.into()),
            color: look.map(|(_, hue)| hue.into()),
            computer: None,
        };
        self.by(device, Op::FolderAdd { id, d });
        id
    }

    fn doc(&mut self, device: &str, folder: FolderId) -> DocId {
        let id = Ulid::generate();
        let d = DocAdd {
            file: id.to_string(),
            order: "a0".into(),
            folder: Some(folder),
            ..DocAdd::default()
        };
        self.by(device, Op::DocAdd { id, d });
        id
    }

    /// As every version up to 1.60 made it: the folder, and the diagram right after.
    fn ours(&mut self) -> (FolderId, DocId) {
        let id = self.folder("mac", HOME, Some((ICON, HUE)));
        (id, self.doc("mac", id))
    }

    fn state(&self) -> State {
        State::replay(&self.events)
    }

    fn look(&self, id: FolderId) -> (Option<String>, Option<String>) {
        let one = &self.state().folders[&id];
        (one.icon.clone(), one.color.clone())
    }
}

const BARE: (Option<String>, Option<String>) = (None, None);

fn worn() -> (Option<String>, Option<String>) {
    (Some(ICON.into()), Some(HUE.into()))
}

fn a_look(icon: Option<&str>, hue: Option<&str>) -> Look {
    Look {
        icon: Some(icon.map(str::to_string)),
        color: Some(hue.map(str::to_string)),
    }
}

fn into(folder: Option<FolderId>) -> Filed {
    Filed {
        folder: Some(folder),
        ..Filed::default()
    }
}

#[test]
fn one_with_documents_is_a_folder_like_any_other() {
    let mut told = Told::new();
    let (id, doc) = told.ours();
    assert_eq!(told.look(id), BARE);
    assert!(told.state().shows_folder(id));
    assert_eq!(told.state().docs[&doc].folder, Some(id));
}

#[test]
fn an_empty_one_is_not_on_the_shelves_and_comes_back_with_what_returns_to_it() {
    let mut told = Told::new();
    let (id, doc) = told.ours();
    told.by(
        "mac",
        Op::DocMove {
            id: doc,
            d: into(None),
        },
    );
    assert!(!told.state().shows_folder(id));
    assert!(told.state().docs.contains_key(&doc));

    told.by(
        "mac",
        Op::DocMove {
            id: doc,
            d: into(Some(id)),
        },
    );
    assert!(told.state().shows_folder(id));
}

#[test]
fn what_was_put_away_thrown_out_or_stands_inside_keeps_it_in_sight() {
    for put_away in [(|id| Op::DocArchive { id }) as fn(DocId) -> Op, |id| {
        Op::DocTrash { id, with: None }
    }] {
        let mut told = Told::new();
        let (id, doc) = told.ours();
        told.by("mac", put_away(doc));
        assert!(told.state().shows_folder(id));
    }
    let mut told = Told::new();
    let (id, doc) = told.ours();
    told.by("mac", Op::DocDelete { id: doc });
    assert!(!told.state().shows_folder(id));
    let within = told.folder("mac", "Dentro", None);
    told.by(
        "mac",
        Op::FolderMove {
            id: within,
            d: into(Some(id)),
        },
    );
    assert!(told.state().shows_folder(id));
}

#[test]
fn one_the_person_made_theirs_stands_as_they_left_it_and_empty_too() {
    let named = |id| Op::FolderRename {
        id,
        d: Name {
            name: "Arquitectura".into(),
        },
    };
    let away = |id| Op::FolderArchive { id };
    let moved = |id| Op::FolderMove { id, d: into(None) };
    for touch in [named as fn(FolderId) -> Op, away, moved] {
        let mut told = Told::new();
        let (id, doc) = told.ours();
        told.by("mac", touch(id));
        told.by("mac", Op::DocDelete { id: doc });
        assert_eq!(told.look(id), worn());
        assert!(told.state().shows_folder(id));
    }

    let mut told = Told::new();
    let (id, _) = told.ours();
    let d = a_look(Some("star"), Some(HUE));
    told.by("mac", Op::FolderLook { id, d });
    assert_eq!(told.look(id), (Some("star".into()), Some(HUE.into())));
}

#[test]
fn moving_the_others_around_it_does_not_make_it_the_persons() {
    let mut told = Told::new();
    let (id, _) = told.ours();
    let d = Filed {
        order: Some("b0".into()),
        ..Filed::default()
    };
    told.by("mac", Op::FolderMove { id, d });
    assert_eq!(told.look(id), BARE);
}

#[test]
fn touched_here_it_stays_with_the_look_it_was_seen_with() {
    let mut told = Told::new();
    let (id, _) = told.ours();
    let d = Name {
        name: "Planos".into(),
    };
    for op in told.state().as_seen_here(vec![Op::FolderRename { id, d }]) {
        told.by("mac", op);
    }
    assert_eq!(told.state().folders[&id].name, "Planos");
    assert_eq!(told.look(id), BARE);

    let mut told = Told::new();
    let (id, _) = told.ours();
    let d = Look {
        icon: Some(Some("star".into())),
        color: None,
    };
    for op in told.state().as_seen_here(vec![Op::FolderLook { id, d }]) {
        told.by("mac", op);
    }
    assert_eq!(told.look(id), (Some("star".into()), None));

    let plain = told.folder("mac", "Otra", None);
    let op = Op::FolderArchive { id: plain };
    assert_eq!(told.state().as_seen_here(vec![op.clone()]), vec![op]);
}

#[test]
fn one_made_by_hand_by_an_assistant_undone_or_from_a_parcel_is_left() {
    let mut told = Told::new();
    let mine = told.folder("mac", HOME, Some((ICON, HUE)));
    told.later(60).doc("mac", mine);
    assert_eq!(told.look(mine), worn());

    let mut told = Told::new();
    let mine = told.folder("mac", HOME, Some((ICON, HUE)));
    told.doc("pc", mine);
    assert_eq!(told.look(mine), worn());

    let mut told = Told::new();
    let mine = told.folder("mac", HOME, None);
    assert!(told.state().shows_folder(mine));

    let unlike: [fn(&mut Event); 3] = [
        |event| event.via = Some("claude-code".into()),
        |event| event.undo = true,
        |event| event.batch = Some(Ulid::generate()),
    ];
    for marked in unlike {
        let mut told = Told::new();
        let (id, _) = told.ours();
        marked(&mut told.events[0]);
        assert_eq!(told.look(id), worn());
    }
}

#[test]
fn one_only_dressed_by_tisty_loses_that_look_and_stays() {
    let mut told = Told::new();
    let id = told.folder("mac", HOME, None);
    let d = a_look(Some(ICON), Some(HUE));
    told.by("mac", Op::FolderLook { id, d: d.clone() }).batch = Some(Ulid::generate());
    assert_eq!(told.look(id), BARE);
    assert!(told.state().shows_folder(id));

    told.by("mac", Op::FolderLook { id, d });
    assert_eq!(
        told.look(id),
        worn(),
        "chosen by hand, it is a look like any other"
    );
}

#[test]
fn one_dressed_by_two_computers_before_they_met_loses_that_look_too() {
    let mut told = Told::new();
    let id = told.folder("mac", HOME, None);
    let d = a_look(Some(ICON), Some(HUE));
    for by in ["mac", "pc"] {
        told.by(by, Op::FolderLook { id, d: d.clone() }).batch = Some(Ulid::generate());
    }
    assert_eq!(told.look(id), BARE);
    assert!(told.state().shows_folder(id));
}

#[test]
fn what_another_computer_did_offline_is_never_undone() {
    let named = |id| Op::FolderRename {
        id,
        d: Name {
            name: "Arquitectura".into(),
        },
    };
    let mut told = Told::new();
    let (id, doc) = told.ours();
    told.by("mac", Op::DocDelete { id: doc });
    assert!(!told.state().shows_folder(id));

    told.later(3600).by("pc", named(id));
    let late = told.doc("pc", id);
    let state = told.state();
    assert_eq!(state.folders[&id].name, "Arquitectura");
    assert_eq!(state.docs[&late].folder, Some(id));
    assert!(state.shows_folder(id));
}

#[test]
fn a_cache_carried_a_step_at_a_time_says_the_same_as_the_whole_log() {
    let mut told = Told::new();
    told.ours();
    let mut step = State::default();
    for event in &told.events {
        step.apply(event);
    }
    assert_eq!(step.folders, told.state().folders);
    let born = &told.events[1];
    let first = State::replay(&told.events);
    assert_eq!(first.written_on_by(born).len(), 2, "the folder's row too");
}
