use serde_json::json;
use tisty_core::Op;
use tisty_core::event::FolderAdd;
use tisty_core::model::FolderId;
use tisty_plugin::bars::BarItem;
use tisty_plugin::calls::items::MOST_FOLDERS;
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::Installed;
use ulid::Ulid;

use super::tests::{grant, holding};
use super::*;
use crate::plugins::door::pass::testing::passing;

struct Room {
    session: Session,
    record: Installed,
    adds: Contributes,
    _tmp: tempfile::TempDir,
}

fn bar(id: &str, when: &Value) -> BarItem {
    let said = json!({"id": id, "title": "Open", "where": "folder", "command": "go", "when": when});
    serde_json::from_value(said).unwrap()
}

fn room() -> Room {
    let tmp = tempfile::tempdir().unwrap();
    let paths = tisty_core::Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    let every = ["ui.commands", "ui.bars", "docs.read"].map(|one| grant(one, Reach::Everything));
    let bars = vec![
        bar("open", &json!({"folder": "told"})),
        bar("keep", &json!({"folder": "root"})),
    ];
    Room {
        session: Session::at(paths).unwrap(),
        record: Installed {
            api: "1.1.0".to_owned(),
            ..holding("kanban", every.into())
        },
        adds: Contributes {
            bars,
            ..Contributes::default()
        },
        _tmp: tmp,
    }
}

impl Room {
    fn folder(&mut self) -> FolderId {
        let id = Ulid::generate();
        let d = FolderAdd {
            name: "Work".to_owned(),
            order: "a0".to_owned(),
            parent: None,
            icon: None,
            color: None,
            computer: None,
        };
        self.session.commit(Op::FolderAdd { id, d }).unwrap();
        id
    }

    fn says(&self, item: Value) -> Result<(), Refused> {
        let asked = read::<UiSetItems>(&json!({ "items": [item] })).map_err(|fault| fault.why)?;
        let pass = passing(&self.record);
        let said = judged(&self.session.state, &pass, &self.adds, asked, None);
        said.map(drop).map_err(|fault| fault.why)
    }

    fn open_in(&self, folders: &[FolderId]) -> Result<(), Refused> {
        self.says(json!({"kind": "bar", "id": "open", "folders": folders}))
    }
}

#[test]
fn an_option_is_told_only_folders_the_plugin_reads() {
    let mut room = room();
    let (work, home) = (room.folder(), room.folder());
    assert_eq!(room.open_in(&[work, home]), Ok(()));
    assert_eq!(room.open_in(&[]), Ok(()));
    assert_eq!(
        room.open_in(&[work, Ulid::generate()]),
        Err(Refused::Missing)
    );

    let read = grant("docs.read", Reach::Folder(home.to_string()));
    *room.record.granted.last_mut().unwrap() = read;
    assert_eq!(room.open_in(&[home]), Ok(()));
    assert_eq!(room.open_in(&[home, work]), Err(Refused::Missing));
}

#[test]
fn folders_go_only_on_an_option_that_waits_for_them_and_in_a_few() {
    let mut room = room();
    let work = room.folder();
    let other = json!({"kind": "bar", "id": "keep", "folders": [work]});
    assert_eq!(room.says(other), Err(Refused::Invalid));
    assert_eq!(room.open_in(&[work; MOST_FOLDERS]), Ok(()));
    let many = [work; MOST_FOLDERS + 1];
    assert_eq!(room.open_in(&many), Err(Refused::Invalid));
}

#[test]
fn a_plugin_made_for_1_0_names_no_folders() {
    let args = json!({"items": [{"kind": "bar", "id": "open", "folders": []}]});
    let said = |next| promised::taken(next, Method::UiSetItems, &args);
    assert_eq!(said(false), Err(invalid()));
    assert_eq!(said(true), Ok(()));
}

#[test]
fn a_folder_made_beside_a_window_left_behind_is_there_for_the_plugin() {
    let mut room = room();
    let paths = room.session.paths.clone();
    let mut left = Session::at(paths).unwrap();
    let made = room.folder();
    left.fell_behind();
    assert!(!left.state.folders.contains_key(&made));

    let (state, _) = caught_up_with(&Mutex::new(left));
    assert!(state.folders.contains_key(&made));
}
