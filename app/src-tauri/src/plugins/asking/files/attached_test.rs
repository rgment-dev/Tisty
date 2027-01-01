use serde_json::json;
use tisty_core::Op;
use tisty_core::api::documents::attach::HELD_UP_TO;
use tisty_core::event::{DocAdd, FolderAdd, Refer, Said, TaskAdd};
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::{Grant, Installed};
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

use super::*;
use crate::plugins::door::pass::testing::passing;

const ALL: &[&str] = &[ATTACHED, CONTENT, "docs.read", "tasks.read"];

pub fn plugin(permissions: &[&str]) -> Installed {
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

pub struct Room {
    pub session: Mutex<Session>,
    pub tmp: tempfile::TempDir,
}

impl Room {
    pub fn new() -> Self {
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
    pub fn file(&self, name: &str, says: &[u8]) -> String {
        let at = self.tmp.path().join(name);
        std::fs::write(&at, says).unwrap();
        let data = held(&self.session).paths.data().to_path_buf();
        let kept = attach::keep(&at, &data, HELD_UP_TO).unwrap();
        self.commit(kept.told(attach::Via::Window));
        attach::canonical(&kept.at).unwrap()
    }

    pub fn doc(&self, file: &str, folder: Option<Ulid>) -> (Ulid, String) {
        self.written(file, |d| d.folder = folder)
    }

    fn written(&self, file: &str, put: impl FnOnce(&mut DocAdd)) -> (Ulid, String) {
        let id = Ulid::generate();
        let words = format!("# Trip\n\n![map]({file})\n");
        let made = {
            let now = held(&self.session);
            tisty_core::docs::create(&now.paths.docs(), &now.config.device_id, &words)
                .unwrap()
                .id
        };
        let mut d = DocAdd {
            file: made.clone(),
            order: "a0".into(),
            ..DocAdd::default()
        };
        put(&mut d);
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

    pub fn indexed(&self) {
        let paths = held(&self.session).paths.clone();
        tisty_core::links::kept_up(&paths, tisty_core::links::Round::Starting).unwrap();
    }

    fn listed(&self, record: &Installed, of: serde_json::Value) -> Result<Vec<String>, Refused> {
        self.paged(record, of, &every()).map(|all| all.0)
    }

    fn paged(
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

    pub fn read(&self, record: &Installed, id: &str, form: FileForm) -> Result<String, Refused> {
        let file: Inside = serde_json::from_value(json!(id)).unwrap();
        self.shaped(record, &file, form, || {})
    }

    fn shaped(
        &self,
        record: &Installed,
        file: &Inside,
        form: FileForm,
        meanwhile: impl FnOnce(),
    ) -> Result<String, Refused> {
        let shape = |name: &str, bytes: &[u8]| {
            meanwhile();
            Ok(format!("{name}: {}", String::from_utf8_lossy(bytes)))
        };
        self.kept(record, |kept| kept.read(file, form, 1_000, shape))
            .map_err(|fault| fault.why)
    }

    /// A page of a task that shows the file.
    fn page(&self, task: Ulid, file: &str) -> (Ulid, String) {
        self.written(file, |d| d.task_of = Some(task))
    }

    fn kept<T>(&self, record: &Installed, ask: impl FnOnce(&Kept<'_>) -> T) -> T {
        self.kept_within(LISTS_WITHIN, record, ask)
    }

    fn kept_within<T>(
        &self,
        within: Duration,
        record: &Installed,
        ask: impl FnOnce(&Kept<'_>) -> T,
    ) -> T {
        ask(&Kept {
            within,
            session: &self.session,
            pass: &passing(record),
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
    assert_eq!(room.paged(&one, of.clone(), &flat).unwrap().0, ["map.png"]);
    let words = Wanted {
        endings: Some(vec!["TXT".to_owned()]),
        ..every()
    };
    assert_eq!(
        room.paged(&one, of.clone(), &words).unwrap().0,
        ["below.txt"]
    );
    let rest = Wanted {
        after: Some(below),
        ..every()
    };
    assert_eq!(
        room.paged(&one, of, &rest).unwrap(),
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
fn the_page_of_a_task_shows_its_files_only_to_who_may_read_that_page() {
    let room = Room::new();
    let (own, paged) = (room.file("own.txt", b"o"), room.file("paged.txt", b"p"));
    let task = room.task(&own);
    let (id, page) = room.page(task, &paged);
    room.indexed();
    let of = json!({ "task": task });
    let only_tasks = plugin(&[ATTACHED, CONTENT, "tasks.read"]);
    let read = |record: &Installed| room.read(record, &paged, FileForm::Text);

    assert_eq!(room.listed(&only_tasks, of.clone()).unwrap(), ["own.txt"]);
    assert_eq!(read(&only_tasks), Err(Refused::Missing));
    let both = room.listed(&plugin(ALL), of.clone()).unwrap();
    assert_eq!(both, ["own.txt", "paged.txt"]);
    let of_page = room.listed(&plugin(ALL), json!({ "doc": page })).unwrap();
    assert_eq!(of_page, ["paged.txt"]);
    assert_eq!(read(&plugin(ALL)).unwrap(), "paged.txt: p");

    room.commit(Op::DocLock { id });
    assert_eq!(room.listed(&plugin(ALL), of).unwrap(), ["own.txt"]);
    assert_eq!(read(&plugin(ALL)), Err(Refused::Missing));
}

#[test]
fn what_keeps_passwords_or_keys_is_neither_listed_nor_read() {
    let room = Room::new();
    let folder = room.folder(None);
    for name in [
        "keys.kdbx",
        ".npmrc",
        "id_rsa",
        "credentials.json",
        ".git-credentials",
    ] {
        let file = room.file(name, name.as_bytes());
        room.doc(&file, Some(folder));
        room.indexed();
        let one = plugin(ALL);
        let of = json!({ "attached": file });
        assert_eq!(room.listed(&one, of), Err(Refused::Unfit), "{name}");
        assert_eq!(
            room.read(&one, &file, FileForm::Bytes),
            Err(Refused::Unfit),
            "{name}"
        );
    }
    let none: Vec<String> = Vec::new();
    assert_eq!(
        room.listed(&plugin(ALL), json!({ "folder": folder }))
            .unwrap(),
        none
    );
}

#[test]
fn only_the_very_bytes_tisty_kept_are_given_and_only_while_in_sight() {
    let room = Room::new();
    let map = room.file("map.txt", b"the map");
    let (id, _) = room.doc(&map, None);
    room.indexed();
    let one = plugin(ALL);
    let file: Inside = serde_json::from_value(json!(map)).unwrap();
    let locks = || room.commit(Op::DocLock { id });
    assert_eq!(
        room.shaped(&one, &file, FileForm::Text, locks),
        Err(Refused::Missing)
    );
    room.commit(Op::DocUnlock { id });
    let data = held(&room.session).paths.data().to_path_buf();
    std::fs::write(data.join(&map), b"another").unwrap();
    assert_eq!(room.read(&one, &map, FileForm::Text), Err(Refused::Changed));
}

#[test]
fn a_folder_out_of_reach_is_told_as_one_that_is_not_there() {
    let room = Room::new();
    let (mine, other) = (room.folder(None), room.folder(None));
    let map = room.file("map.png", b"p");
    room.doc(&map, Some(other));
    room.indexed();
    let mut one = plugin(ALL);
    for grant in one.granted.iter_mut().filter(|one| one.id == "docs.read") {
        grant.reach = Reach::Folder(mine.to_string());
    }
    let none: Vec<String> = Vec::new();
    assert_eq!(room.listed(&one, json!({ "folder": mine })).unwrap(), none);
    for id in [other, Ulid::generate()] {
        assert_eq!(
            room.listed(&one, json!({ "folder": id })),
            Err(Refused::Missing)
        );
    }
}

#[test]
fn a_file_that_something_hidden_uses_too_is_hidden_with_it() {
    let room = Room::new();
    let folder = room.folder(None);
    let files =
        ["locked.txt", "diary.txt", "paged.txt"].map(|name| room.file(name, name.as_bytes()));
    for file in &files {
        room.doc(file, Some(folder));
    }
    let (locked, _) = room.doc(&files[0], None);
    room.written(&files[1], |d| {
        d.said.get_or_insert_with(|| Said::of("# Day")).diary = true;
    });
    let (page, _) = room.page(room.task(&files[2]), &files[2]);
    for id in [locked, page] {
        room.commit(Op::DocLock { id });
    }
    room.indexed();
    let one = plugin(ALL);
    let none: Vec<String> = Vec::new();
    assert_eq!(
        room.listed(&one, json!({ "folder": folder })).unwrap(),
        none
    );
    for file in &files {
        let of = json!({ "attached": file });
        assert_eq!(room.listed(&one, of), Err(Refused::Missing), "{file}");
        assert_eq!(
            room.read(&one, file, FileForm::Text),
            Err(Refused::Missing),
            "{file}"
        );
    }
    let opens = plugin(&[ATTACHED, CONTENT, "docs.read", "tasks.read", "docs.locked"]);
    let listed = room.listed(&opens, json!({ "folder": folder })).unwrap();
    assert_eq!(listed, ["locked.txt", "paged.txt"]);
}

#[test]
fn a_file_stays_hidden_while_the_hidden_page_of_its_task_cannot_be_read() {
    let room = Room::new();
    let folder = room.folder(None);
    let file = room.file("paged.txt", b"p");
    room.doc(&file, Some(folder));
    let task = room.task(&file);
    let (page, body) = room.page(task, &file);
    room.commit(Op::DocLock { id: page });
    room.indexed();
    let docs = held(&room.session).paths.docs();
    std::fs::remove_file(docs.join(format!("{body}.md"))).unwrap();
    let one = plugin(ALL);
    let of = json!({ "attached": file });
    assert_eq!(room.listed(&one, of), Err(Refused::Missing));
    let read = room.read(&one, &file, FileForm::Text);
    assert_eq!(read, Err(Refused::Missing));
    let opens = plugin(&[ATTACHED, CONTENT, "docs.read", "tasks.read", "docs.locked"]);
    assert!(room.read(&opens, &file, FileForm::Text).is_ok());
}

#[test]
fn a_file_used_too_in_a_folder_the_plugin_was_not_given_or_put_away_is_still_seen() {
    let room = Room::new();
    let (mine, other) = (room.folder(None), room.folder(None));
    let logo = room.file("logo.png", b"l");
    room.doc(&logo, Some(mine));
    room.doc(&logo, Some(other));
    let (old, _) = room.doc(&logo, Some(mine));
    room.commit(Op::DocArchive { id: old });
    room.indexed();
    let mut one = plugin(ALL);
    for grant in one.granted.iter_mut().filter(|one| one.id == "docs.read") {
        grant.reach = Reach::Folder(mine.to_string());
    }
    assert_eq!(
        room.listed(&one, json!({ "folder": mine })).unwrap(),
        ["logo.png"]
    );
    assert_eq!(
        room.read(&one, &logo, FileForm::Text).unwrap(),
        "logo.png: l"
    );
}

#[test]
fn with_nothing_indexed_yet_it_is_asked_again_and_never_told_as_none() {
    let room = Room::new();
    let map = room.file("map.png", b"p");
    let (_, doc) = room.doc(&map, None);
    assert_eq!(
        room.listed(&plugin(ALL), json!({ "doc": doc })),
        Err(Refused::Busy)
    );
    let one = room.listed(&plugin(ALL), json!({ "attached": map }));
    assert_eq!(one, Err(Refused::Busy));
    assert_eq!(
        room.read(&plugin(ALL), &map, FileForm::Bytes),
        Err(Refused::Busy)
    );
}

#[test]
fn a_list_that_runs_out_of_time_goes_on_where_it_was_until_the_end() {
    let room = Room::new();
    let folder = room.folder(None);
    for name in ["a.txt", "b.txt", "c.txt"] {
        room.doc(&room.file(name, name.as_bytes()), Some(folder));
    }
    room.indexed();
    let of: Thing = serde_json::from_value(json!({ "folder": folder })).unwrap();
    let (mut wanted, mut names) = (every(), Vec::new());
    for _ in 0..3 {
        let page = room.kept_within(Duration::ZERO, &plugin(ALL), |kept| kept.list(&of, &wanted));
        let page = page.map_err(|fault| fault.why).unwrap();
        names.extend(page.items.into_iter().map(|one| one.name));
        wanted.after = page.next;
    }
    assert_eq!(names, ["a.txt", "b.txt", "c.txt"]);
    assert_eq!(wanted.after, None);
}

#[test]
fn a_page_leaves_no_more_for_later_when_what_is_left_is_not_told_of() {
    let room = Room::new();
    let folder = room.folder(None);
    for name in ["a.txt", "id_rsa", "keys.kdbx", ".npmrc", "credentials.json"] {
        room.doc(&room.file(name, name.as_bytes()), Some(folder));
    }
    room.indexed();
    let of: Thing = serde_json::from_value(json!({ "folder": folder })).unwrap();
    let page = room.kept_within(Duration::ZERO, &plugin(ALL), |kept| {
        kept.list(&of, &every())
    });
    let page = page.map_err(|fault| fault.why).unwrap();
    assert_eq!((page.items.len(), page.next), (1, None));
}

#[test]
fn a_file_of_variables_is_known_though_it_lost_its_marks() {
    for name in [
        "env",
        "env.local",
        "env-production.local",
        "envrc",
        "prod-env.local",
    ] {
        assert_eq!(Hides::of(&as_it_was(name)), Hides::Every, "{name}");
    }
    for name in ["environment.txt", "my-map.png", "notes.md"] {
        assert_eq!(as_it_was(name), name);
        assert!(!keeps_keys(name));
    }
    assert_eq!(name_of("attachments/my-map-1a2b3c4d.png"), "my-map.png");
    assert_eq!(name_of("attachments/plain.png"), "plain.png");
}
