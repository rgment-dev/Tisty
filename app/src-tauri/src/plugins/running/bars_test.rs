use serde_json::{Value, json};
use tisty_core::Op;
use tisty_core::api::syncing::mirror::{Grant as Yes, Pause, named as mirror_of};
use tisty_core::event::{DocAdd, FolderAdd};
use tisty_plugin::calls::items::ItemKind;
use tisty_plugin::family::testing::{Early, early};
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::Grant;
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

use super::*;
use crate::plugins::kept::items::Changed;
use crate::plugins::kept::synced::whose;

const DRAFT: &str = "---\nstate: draft\n---\nWords.";
const READY: &str = "---\nstate: ready\n---\nWords.";

struct Room {
    session: Session,
    items: Items,
    _early: Early,
    _tmp: tempfile::TempDir,
}

fn room() -> Room {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    std::fs::create_dir_all(paths.docs()).unwrap();
    Room {
        session: Session::at(paths).unwrap(),
        items: Items::default(),
        _early: early(),
        _tmp: tmp,
    }
}

fn reader(id: &str, reach: Reach) -> Installed {
    let read = Grant {
        id: "docs.read".to_owned(),
        required: true,
        reach,
        within: None,
    };
    Installed {
        id: id.to_owned(),
        name: id.to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.1.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Loose,
        sealed_by: None,
        declared: vec![read.clone()],
        granted: vec![read],
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

fn option(id: &str, at: &str, when: Value) -> BarItem {
    let said = json!({"id": id, "title": "Send", "where": at, "command": "go", "when": when});
    serde_json::from_value(said).unwrap()
}

impl Room {
    fn folder(&mut self, parent: Option<FolderId>) -> FolderId {
        let id = Ulid::generate();
        let d = FolderAdd {
            name: "Work".to_owned(),
            order: "a0".to_owned(),
            parent,
            icon: None,
            color: None,
            computer: None,
        };
        self.session.commit(Op::FolderAdd { id, d }).unwrap();
        id
    }

    fn doc(&mut self, body: &str, folder: Option<FolderId>) -> String {
        let device = self.session.config.device_id.clone();
        let root = self.session.paths.docs();
        let file = tisty_core::docs::create(&root, &device, body).unwrap().id;
        let d = DocAdd {
            step_of: None,
            wrote: None,
            guest: false,
            sown: false,
            made: None,
            by: None,
            said: None,
            file: file.clone(),
            order: file.clone(),
            folder,
            page_of: None,
            task_of: None,
            edited: None,
            born_open: false,
        };
        let id = Ulid::generate();
        self.session.commit(Op::DocAdd { id, d }).unwrap();
        file
    }

    fn give(&self, folder: FolderId, plugin: &str) {
        let private = self.session.paths.private();
        std::fs::create_dir_all(&private).unwrap();
        let said = json!({"folders": {folder.to_string(): plugin}});
        std::fs::write(private.join("addon-places.json"), said.to_string()).unwrap();
    }

    fn lend(&self, place: &str, plugin: &str, uses: &[&str]) {
        let places = self.session.paths.plugin_places();
        std::fs::create_dir_all(&places).unwrap();
        let at = self.session.paths.docs();
        let said = json!([{
            "id": place, "title": "Notes", "kind": "folder", "uses": uses, "at": at, "real": at,
        }]);
        std::fs::write(places.join(format!("{plugin}.json")), said.to_string()).unwrap();
    }

    fn met(
        &self,
        records: &[Installed],
        at: (Bar, &str),
        bars: &[BarItem],
    ) -> BTreeMap<String, Vec<String>> {
        let state = &self.session.state;
        let paths = &self.session.paths;
        let given = Given::among(state, &paths.private(), records);
        let ground = Ground::new(state, paths, &self.session.config.device_id);
        ground.met(records, at, (&given, &self.items), |_| bars.to_vec())
    }
}

fn said(plugin: &str, options: &[&str]) -> BTreeMap<String, Vec<String>> {
    let options = options.iter().map(|one| (*one).to_owned()).collect();
    [(plugin.to_owned(), options)].into()
}

#[test]
fn an_option_that_waits_for_a_field_goes_only_where_the_document_says_it() {
    let mut room = room();
    let (draft, ready) = (room.doc(DRAFT, None), room.doc(READY, None));
    let plain = room.doc("Words.", None);
    let all = [reader("kanban", Reach::Everything)];
    let state = |says: Value| json!({"filter": {"fields": {"state": says}}});
    let bars = [
        option("send", "doc", state(json!("draft"))),
        option("any", "doc", state(json!(["draft", "ready"]))),
        option("bent", "doc", state(json!("{"))),
        option("shut", "doc", json!({"locked": true})),
        option("over", "folder", json!({"folder": "chosen"})),
    ];

    let at = |file: &str| room.met(&all, (Bar::Doc, file), &bars);

    assert_eq!(at(&draft), said("kanban", &["send", "any"]));
    assert_eq!(at(&ready), said("kanban", &["any"]));
    assert_eq!(at(&plain), said("kanban", &[]));
}

#[test]
fn an_option_that_waits_for_a_folder_goes_in_those_the_person_gave_that_plugin() {
    let mut room = room();
    let given = room.folder(None);
    let (below, other) = (room.folder(Some(given)), room.folder(None));
    let inside = room.doc(DRAFT, Some(below));
    let outside = room.doc(DRAFT, Some(other));
    room.give(given, "kanban");
    let all = ["kanban", "rival"].map(|id| reader(id, Reach::Everything));
    let ready = json!({"folder": "chosen", "filter": {"fields": {"state": "ready"}}});
    let bars = [
        option("page", "doc", json!({"folder": "chosen"})),
        option("ready", "doc", ready),
        option("tidy", "folder", json!({"folder": "chosen"})),
    ];
    let at = |place, id: &str| room.met(&all, (place, id), &bars);

    let here = at(Bar::Doc, &inside);
    assert_eq!(here["kanban"], ["page"]);
    assert!(here["rival"].is_empty());
    assert!(at(Bar::Doc, &outside)["kanban"].is_empty());
    for folder in [given, below] {
        assert_eq!(at(Bar::Folder, &folder.to_string())["kanban"], ["tidy"]);
    }
    assert!(at(Bar::Folder, &other.to_string())["kanban"].is_empty());
}

#[test]
fn an_option_for_a_root_folder_goes_in_no_other_and_only_where_the_plugin_reads() {
    let mut room = room();
    let (work, home) = (room.folder(None), room.folder(None));
    let below = room.folder(Some(work));
    let all = [
        reader("kanban", Reach::Everything),
        reader("rival", Reach::Folder(home.to_string())),
    ];
    let bars = [option("keep", "folder", json!({"folder": "root"}))];
    let at = |id: &str| room.met(&all, (Bar::Folder, id), &bars);

    assert_eq!(at(&work.to_string()), said("kanban", &["keep"]));
    assert_eq!(at(&home.to_string())["rival"], ["keep"]);
    assert_eq!(at(&below.to_string()), said("kanban", &[]));
    assert!(
        at(&Ulid::generate().to_string())
            .values()
            .all(Vec::is_empty)
    );
}

#[test]
fn an_option_for_the_folders_it_is_told_goes_in_those_while_the_plugin_reads_them() {
    let mut room = room();
    let (work, home) = (room.folder(None), room.folder(None));
    let below = room.folder(Some(work));
    let bars = [option("open", "folder", json!({"folder": "told"}))];
    let kanban = reader("kanban", Reach::Everything);
    let tell = |folders: &[FolderId], print: &str| {
        let said = json!({"kind": "bar", "id": "open", "folders": folders});
        let change = Changed {
            named: (ItemKind::Bar, "open".to_owned()),
            change: serde_json::from_value(said).unwrap(),
            in_block: false,
        };
        let whose = ("kanban", print);
        room.items
            .change(whose, &[change], None, &|| false)
            .unwrap();
    };
    let shows = |record: &Installed, id: FolderId| {
        let met = room.met(
            std::slice::from_ref(record),
            (Bar::Folder, &id.to_string()),
            &bars,
        );
        met.get("kanban").is_some_and(|all| all == &["open"])
    };

    assert!(!shows(&kanban, work));
    tell(&[work, home], "abc");
    assert!(shows(&kanban, work) && shows(&kanban, home) && !shows(&kanban, below));
    let narrowed = reader("kanban", Reach::Folder(home.to_string()));
    assert!(!shows(&narrowed, work) && shows(&narrowed, home));
    tell(&[], "abc");
    assert!(!shows(&kanban, work));
    tell(&[work], "another");
    assert!(!shows(&kanban, work));
}

#[test]
fn nothing_is_told_of_a_document_the_plugin_may_not_read() {
    let mut room = room();
    let (work, home) = (room.folder(None), room.folder(None));
    let file = room.doc(DRAFT, Some(home));
    let all = [reader("kanban", Reach::Folder(work.to_string()))];
    let draft = json!({"filter": {"fields": {"state": "draft"}}});
    let bars = [option("send", "doc", draft)];

    for at in [
        (Bar::Doc, file.as_str()),
        (Bar::Doc, "gone-1"),
        (Bar::Task, &file),
    ] {
        assert!(room.met(&all, at, &bars).is_empty(), "{at:?}");
    }
}

#[test]
fn an_option_that_waits_for_a_mirror_goes_by_what_the_book_of_this_computer_says() {
    let mut room = room();
    let work = room.folder(None);
    let (file, apart) = (room.doc(DRAFT, Some(work)), room.doc(DRAFT, None));
    room.give(work, "kanban");
    let mut record = reader("kanban", Reach::Everything);
    let out = Grant {
        id: "mirror.out".to_owned(),
        ..record.granted[0].clone()
    };
    record.declared.push(out.clone());
    record.granted.push(out);
    let by = whose(&record);
    let all = [record];
    let bars = [
        option("stop", "doc", json!({"mirror": "kept"})),
        option("resume", "doc", json!({"mirror": "paused"})),
        option(
            "page",
            "doc",
            json!({"filter": {"fields": {"state": "draft"}}}),
        ),
        option("stopall", "folder", json!({"mirror": "kept"})),
        option("resumeall", "folder", json!({"mirror": "paused"})),
        option("tidy", "folder", json!({"folder": "chosen"})),
    ];
    let folder = work.to_string();
    let shown = |room: &Room, doc: &[&str], over: &[&str]| {
        assert_eq!(
            room.met(&all, (Bar::Doc, &file), &bars),
            said("kanban", doc)
        );
        assert_eq!(
            room.met(&all, (Bar::Folder, &folder), &bars),
            said("kanban", over)
        );
        assert_eq!(
            room.met(&all, (Bar::Doc, &apart), &bars),
            said("kanban", &["page"])
        );
    };
    shown(&room, &["page"], &["tidy"]);

    let id = doc_named(&room.session.state, &file).unwrap().id;
    let union = json!({
        "of": {"docs": [id]},
        "to": [{"place": "notes", "at": "{title}.md"}],
        "ways": {"out": true, "back": false},
    });
    let union = serde_json::from_value(union).unwrap();
    let device = room.session.config.device_id.clone();
    let unions = vec![("notes".to_owned(), Some(union))];
    let now = jiff::Timestamp::now();
    let ops = room.session.state.mirroring(&device, now, &by, unions);
    room.session.commit_all(ops.unwrap()).unwrap();
    shown(&room, &["page"], &["tidy"]);

    let home = room.session.paths.mirrors();
    let mirror = mirror_of(&by, "notes");
    let mut book = Book::fresh(&tisty_core::machine::here().unwrap());
    let agreed = Yes {
        said: room.session.state.mirrors().next().unwrap().print(),
        ..Yes::default()
    };
    book.grant(&mirror, Some(agreed));
    book.keep(&home).unwrap();
    shown(&room, &["page"], &["tidy"]);

    room.lend("notes", "kanban", &["in"]);
    shown(&room, &["page"], &["tidy"]);
    room.lend("notes", "kanban", &["out"]);
    shown(&room, &["stop", "page"], &["stopall", "tidy"]);

    let what = Pause {
        mirror,
        doc: None,
        place: None,
    };
    book.pause(what, true);
    book.keep(&home).unwrap();
    shown(&room, &["resume", "page"], &["resumeall", "tidy"]);
}
