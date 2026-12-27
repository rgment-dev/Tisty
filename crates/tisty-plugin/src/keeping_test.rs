use super::*;
use crate::directory::{Directory, Reason, Withdrawn};
use crate::health::{Fault, HEALTH};
use crate::manifest::Reach;
use crate::record::{Grant, RECORDS, REMOVED, TURNED_OFF};
use crate::trust::Provenance;

struct Room {
    cache: tempfile::TempDir,
    private: tempfile::TempDir,
}

fn put(at: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, bytes).unwrap();
}

fn showing(id: &str, provenance: Provenance, permission: &str) -> Installed {
    let granted = vec![Grant {
        id: permission.to_owned(),
        required: false,
        reach: Reach::Everything,
        within: None,
    }];
    Installed {
        id: id.to_owned(),
        name: id.to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: "abc".to_owned(),
        provenance,
        sealed_by: None,
        declared: granted.clone(),
        granted,
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: crate::runs::Stated::default(),
    }
}

fn agents() -> Installed {
    let one = showing(
        "agents",
        Provenance::ReviewedToChangeTisty,
        cards::PERMISSION,
    );
    assert!(one.is_official());
    one
}

fn board() -> Installed {
    showing("board", Provenance::Listed, trees::PERMISSION)
}

fn withdrawing(id: &str) -> Directory {
    Directory {
        issued: 5,
        entries: Vec::new(),
        abouts: None,
        withdrawn: vec![Withdrawn {
            id: id.to_owned(),
            versions: vec!["1.0.0".to_owned()],
            reason: Reason::Security,
            why: "It sent the titles of tasks away.".to_owned(),
            on: "2026-12-21".to_owned(),
        }],
    }
}

impl Room {
    fn with(all: &[Installed]) -> Self {
        let room = Self {
            cache: tempfile::tempdir().unwrap(),
            private: tempfile::tempdir().unwrap(),
        };
        for one in all {
            room.install(one);
        }
        room
    }

    fn install(&self, one: &Installed) {
        let at = self.cache.path().join(RECORDS);
        put(
            &at.join(format!("{}.json", one.id)),
            &serde_json::to_vec(one).unwrap(),
        );
    }

    fn mark(&self, mark: &str, id: &str) {
        put(&self.cache.path().join(mark).join(id), b"");
    }

    fn choose(&self, plugin: Option<&str>) {
        let mut chosen = Chosen::default();
        chosen
            .kinds
            .insert(FOLDER.to_owned(), plugin.map(str::to_owned));
        put(
            &self.private.path().join(CHOSEN),
            &serde_json::to_vec(&chosen).unwrap(),
        );
    }

    fn marks(&self, marks: &Marks) {
        put(&self.cache.path().join(HEALTH), &marks.written());
    }

    fn kept(&self, community: bool) -> Option<String> {
        folder_kept_by(self.cache.path(), self.private.path(), community)
    }

    fn is_kept_by(&self, id: Option<&str>) {
        assert_eq!(self.kept(true).as_deref(), id);
    }
}

#[test]
fn nobody_keeps_the_folder_until_one_that_shows_it_is_installed() {
    let room = Room::with(&[]);
    room.is_kept_by(None);

    room.install(&showing(
        "diary",
        Provenance::ReviewedToChangeTisty,
        "docs.read",
    ));
    room.is_kept_by(None);

    room.install(&agents());
    room.is_kept_by(Some("agents"));
}

#[test]
fn any_of_tistys_own_that_shows_the_folder_keeps_it_whatever_its_name() {
    let own = showing(
        "ideas",
        Provenance::ReviewedToChangeTisty,
        trees::PERMISSION,
    );

    Room::with(&[own]).is_kept_by(Some("ideas"));
}

#[test]
fn one_the_person_turned_off_or_removed_keeps_nothing_whoever_made_it() {
    for (one, other) in [(agents(), board()), (board(), agents())] {
        for mark in [TURNED_OFF, REMOVED] {
            let room = Room::with(std::slice::from_ref(&one));
            room.choose(Some(&one.id));
            room.is_kept_by(Some(&one.id));

            room.mark(mark, &one.id);
            room.is_kept_by(None);

            room.install(&other);
            let stands_in = other.is_official().then_some(other.id.as_str());
            room.is_kept_by(stands_in);
        }
    }
}

#[test]
fn another_keeps_it_only_once_the_person_chose_it_and_while_community_plugins_are_on() {
    let room = Room::with(&[board()]);
    room.is_kept_by(None);
    room.choose(None);
    room.is_kept_by(None);

    room.choose(Some("board"));
    room.is_kept_by(Some("board"));
    assert_eq!(room.kept(false), None);
}

#[test]
fn one_that_failed_still_keeps_it_whoever_made_it() {
    for one in [agents(), board()] {
        let room = Room::with(std::slice::from_ref(&one));
        room.choose(Some(&one.id));
        let mut marks = Marks::default();
        marks.stop(&one.id, Fault::Silent);
        marks.pause(&one.id, true);
        room.marks(&marks);

        room.is_kept_by(Some(&one.id));
    }
}

#[test]
fn one_the_directory_withdrew_or_without_its_permission_keeps_nothing_whoever_made_it() {
    for one in [agents(), board()] {
        let room = Room::with(std::slice::from_ref(&one));
        room.choose(Some(&one.id));
        let mut bare = one.clone();
        bare.granted.clear();
        room.install(&bare);
        room.is_kept_by(None);
        room.install(&one);
        room.is_kept_by(Some(&one.id));

        let mut marks = Marks::default();
        assert!(marks.withdraw(&one, &withdrawing(&one.id)));
        room.marks(&marks);
        room.is_kept_by(None);

        assert!(marks.turn_on(&one.id));
        room.marks(&marks);
        room.is_kept_by(Some(&one.id));
    }
}

#[test]
fn marks_that_do_not_read_leave_the_folder_with_nobody_and_a_choice_that_does_not_with_tistys_own()
{
    let room = Room::with(&[agents(), board()]);
    put(&room.private.path().join(CHOSEN), b"{");
    room.is_kept_by(Some("agents"));

    put(&room.cache.path().join(HEALTH), b"{");
    room.is_kept_by(None);
}
