use serde_json::json;
use tisty_core::Op;
use tisty_core::api::documents::attach::HELD_UP_TO;
use tisty_core::event::{DocAdd, FolderAdd, Refer, TaskAdd};
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::Grant;
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

use super::*;

const ALL: &[&str] = &[ATTACHED, CONTENT, "docs.read", "tasks.read"];

fn plugin(permissions: &[&str]) -> Installed {
    let granted: Vec<Grant> = permissions
        .iter()
        .map(|id| Grant {
            id: (*id).to_owned(),
            required: true,
            reach: Reach::Everything,
            within: None,
        })
        .collect();
    Installed {
        id: "viewer".to_owned(),
        name: "Viewer".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.1.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Loose,
        sealed_by: None,
        declared: granted.clone(),
        granted,
        guides: Default::default(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

struct Room {
    session: Mutex<Session>,
    tmp: tempfile::TempDir,
}

impl Room {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        Self {
            session: Mutex::new(Session::at(paths).unwrap()),
            tmp,
        }
    }

    fn commit(&self, op: Op) {
        held(&self.session).commit(op).unwrap();
    }

    /// Kept in Tisty, and its name there.
    fn file(&self, name: &str, says: &[u8]) -> String {
        let at = self.tmp.path().join(name);
        std::fs::write(&at, says).unwrap();
        let data = held(&self.session).paths.data().to_path_buf();
        let kept = attach::keep(&at, &data, HELD_UP_TO).unwrap();
        self.commit(kept.told(attach::Via::Window));
        attach::canonical(&kept.at).unwrap()
    }

    fn doc(&self, file: &str, folder: Option<Ulid>) -> (Ulid, String) {
        let id = Ulid::generate();
        let words = format!("# Trip\n\n![map]({file})\n");
        let made = {
            let now = held(&self.session);
            tisty_core::docs::create(&now.paths.docs(), &now.config.device_id, &words)
                .unwrap()
                .id
        };
        let d = DocAdd {
            file: made.clone(),
            order: "a0".into(),
            folder,
            ..DocAdd::default()
        };
        self.commit(Op::DocAdd { id, d });
        (id, made)
    }

    fn task(&self, file: &str) -> Ulid {
        let id = Ulid::generate();
        let d = TaskAdd::new("Pack", "a0");
        self.commit(Op::TaskAdd { id, d });
        let d = Refer {
            new: true,
            target: Some(file.to_owned()),
            ..Refer::to(Ulid::generate())
        };
        self.commit(Op::TaskRef { id, d });
        id
    }

    fn folder(&self, parent: Option<Ulid>) -> Ulid {
        let id = Ulid::generate();
        let d = FolderAdd {
            name: "F".into(),
            order: "a0".into(),
            parent,
            icon: None,
            color: None,
            computer: None,
        };
        self.commit(Op::FolderAdd { id, d });
        id
    }

    fn indexed(&self) {
        let paths = held(&self.session).paths.clone();
        tisty_core::links::kept_up(&paths, tisty_core::links::Round::Starting).unwrap();
    }

    fn listed(&self, record: &Installed, of: serde_json::Value) -> Result<Vec<String>, Refused> {
        self.page(record, of, &every()).map(|all| all.0)
    }

    fn page(
        &self,
        record: &Installed,
        of: serde_json::Value,
        wanted: &Wanted,
    ) -> Result<(Vec<String>, Option<String>), Refused> {
        let of: Thing = serde_json::from_value(of).unwrap();
        let all = self
            .kept(record, |kept| kept.list(&of, wanted))
            .map_err(|fault| fault.why)?;
        Ok((
            all.items.into_iter().map(|one| one.name).collect(),
            all.next,
        ))
    }

    fn read(&self, record: &Installed, id: &str, form: FileForm) -> Result<String, Refused> {
        let file: Inside = serde_json::from_value(json!(id)).unwrap();
        let read = self.kept(record, |kept| kept.read(&file, form, 1_000));
        let (name, bytes) = read.map_err(|fault| fault.why)?;
        Ok(format!("{name}: {}", String::from_utf8(bytes).unwrap()))
    }

    fn kept<T>(&self, record: &Installed, ask: impl FnOnce(&Kept<'_>) -> T) -> T {
        ask(&Kept {
            session: &self.session,
            record,
            stopped: &|| false,
        })
    }
}

fn every() -> Wanted {
    Wanted {
        endings: None,
        deep: true,
        after: None,
    }
}

#[test]
fn the_files_of_a_document_a_task_and_a_folder_are_listed_with_their_own_names() {
    let room = Room::new();
    let (map, note) = (room.file("Map.png", b"p"), room.file("notes.txt", b"n"));
    let below = room.file("below.txt", b"b");
    let folder = room.folder(None);
    let (_, doc) = room.doc(&map, Some(folder));
    room.doc(&below, Some(room.folder(Some(folder))));
    let task = room.task(&note);
    room.indexed();
    let one = plugin(ALL);

    assert_eq!(
        room.listed(&one, json!({ "doc": doc })).unwrap(),
        ["map.png"]
    );
    assert_eq!(
        room.listed(&one, json!({ "task": task })).unwrap(),
        ["notes.txt"]
    );
    let of = json!({ "folder": folder });
    assert_eq!(
        room.listed(&one, of.clone()).unwrap(),
        ["below.txt", "map.png"]
    );
    let flat = Wanted {
        deep: false,
        ..every()
    };
    assert_eq!(room.page(&one, of.clone(), &flat).unwrap().0, ["map.png"]);
    let words = Wanted {
        endings: Some(vec!["TXT".to_owned()]),
        ..every()
    };
    assert_eq!(
        room.page(&one, of.clone(), &words).unwrap().0,
        ["below.txt"]
    );
    let rest = Wanted {
        after: Some(below),
        ..every()
    };
    assert_eq!(
        room.page(&one, of, &rest).unwrap(),
        (vec!["map.png".to_owned()], None)
    );
    assert_eq!(
        room.listed(&one, json!({ "attached": map })).unwrap(),
        ["map.png"]
    );
    assert_eq!(
        room.read(&one, &note, FileForm::Text).unwrap(),
        "notes.txt: n"
    );
}

/// Why `files.attached` is given with no question to who had `links.read`: it reaches nothing by itself.
#[test]
fn it_tells_nothing_of_a_document_nor_of_a_task_the_plugin_may_not_read() {
    let room = Room::new();
    let (map, note) = (room.file("map.png", b"p"), room.file("notes.txt", b"n"));
    let (_, doc) = room.doc(&map, None);
    let task = room.task(&note);
    let loose = room.file("loose.txt", b"nobody uses it");
    room.indexed();

    let alone = plugin(&["links.read", ATTACHED, CONTENT]);
    let of_docs = plugin(&["links.read", ATTACHED, CONTENT, "docs.read"]);
    let asked = [
        json!({ "doc": doc }),
        json!({ "task": task }),
        json!({ "attached": map }),
        json!({ "attached": note }),
    ];
    for of in &asked {
        assert_eq!(
            room.listed(&alone, of.clone()),
            Err(Refused::Missing),
            "{of}"
        );
    }
    for of in [&asked[1], &asked[3]] {
        assert_eq!(
            room.listed(&of_docs, of.clone()),
            Err(Refused::Missing),
            "{of}"
        );
    }
    assert_eq!(
        room.listed(&of_docs, asked[0].clone()).unwrap(),
        ["map.png"]
    );
    for id in [&map, &note] {
        for form in [FileForm::Text, FileForm::Bytes, FileForm::Preview] {
            assert_eq!(room.read(&alone, id, form), Err(Refused::Missing));
        }
    }
    assert_eq!(
        room.read(&plugin(ALL), &loose, FileForm::Text),
        Err(Refused::Missing)
    );
    assert_eq!(
        room.read(
            &plugin(ALL),
            "attachments/none-1a2b3c4d.txt",
            FileForm::Text
        ),
        Err(Refused::Missing)
    );
}

#[test]
fn a_locked_document_shows_its_files_only_to_who_may_read_locked_ones() {
    let room = Room::new();
    let map = room.file("map.png", b"p");
    let (id, doc) = room.doc(&map, None);
    room.commit(Op::DocLock { id });
    room.indexed();
    let of = json!({ "doc": doc });
    assert_eq!(room.listed(&plugin(ALL), of.clone()), Err(Refused::Missing));
    assert_eq!(
        room.read(&plugin(ALL), &map, FileForm::Bytes),
        Err(Refused::Missing)
    );
    let opens = plugin(&[ATTACHED, "docs.read", "docs.locked"]);
    assert_eq!(room.listed(&opens, of).unwrap(), ["map.png"]);
}

#[test]
fn each_permission_gives_what_it_says_and_one_file_is_never_all_of_them() {
    let room = Room::new();
    let map = room.file("map.png", b"p");
    let (_, doc) = room.doc(&map, None);
    room.indexed();
    let lacks = |said: Result<String, Refused>| said == Err(Refused::Denied);
    let card = plugin(&[ATTACHED, "docs.read"]);
    assert!(lacks(room.read(&card, &map, FileForm::Text)));
    assert!(room.read(&card, &map, FileForm::Preview).is_ok());
    let none = plugin(&["files.read", "files.pick", "docs.read"]);
    let listed = room.listed(&none, json!({ "doc": doc }));
    assert_eq!(listed, Err(Refused::Denied));
    let of_a_version = json!({ "attached": map, "version": "one" });
    assert_eq!(room.listed(&card, of_a_version), Err(Refused::Unfit));
}

#[test]
fn one_that_is_not_on_this_computer_or_is_too_long_is_told_apart() {
    let room = Room::new();
    let (map, long) = (
        room.file("map.png", b"p"),
        room.file("long.txt", &[b'a'; 1_001]),
    );
    room.doc(&map, None);
    room.doc(&long, None);
    room.indexed();
    let one = plugin(ALL);
    assert_eq!(room.read(&one, &long, FileForm::Text), Err(Refused::TooBig));
    let data = held(&room.session).paths.data().to_path_buf();
    std::fs::remove_file(data.join(&map)).unwrap();
    assert_eq!(room.read(&one, &map, FileForm::Bytes), Err(Refused::Behind));
}

#[test]
fn a_file_of_variables_is_known_though_it_lost_its_dot() {
    assert_eq!(judged("env"), ".env");
    assert_eq!(judged("env.local"), ".env.local");
    assert_eq!(judged("environment.txt"), "environment.txt");
    assert_eq!(name_of("attachments/my-map-1a2b3c4d.png"), "my-map.png");
    assert_eq!(name_of("attachments/plain.png"), "plain.png");
}
