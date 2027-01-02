use std::collections::BTreeMap;
use std::path::Path;

use serde_json::json;
use tisty_core::event::{DeviceId, DocAdd, FolderAdd, Held, ListAdd, Refer, Said, TaskAdd};
use tisty_core::model::{FolderId, ListId, Tag, TaskId};
use tisty_core::{Op, Store};
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::{Grant, Installed};
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

use super::*;
use crate::plugins::door::bridge::call_until;

const MAP: &str = "attachments/map-1a2b3c4d.png";
const PLAN: &str = "attachments/plan-5e6f7a8b.png";

struct Library {
    store: Store,
    paths: Paths,
    device: DeviceId,
}

impl Library {
    fn new(tmp: &Path) -> Self {
        let paths = Paths::new(tmp.join("data"), tmp.join("config"));
        let device = DeviceId("dev_a".into());
        let store = Store::open(paths.store(), device.clone()).unwrap();
        Self {
            store,
            paths,
            device,
        }
    }

    fn did(&mut self, op: Op) {
        self.store.append(op).unwrap();
    }

    fn list(&mut self, name: &str) -> ListId {
        let id = Ulid::generate();
        let d = ListAdd {
            name: name.into(),
            order: "a0".into(),
            color: Some("teal".into()),
        };
        self.did(Op::ListAdd { id, d });
        id
    }

    fn task(&mut self, title: &str, add: impl FnOnce(&mut TaskAdd)) -> TaskId {
        let id = Ulid::generate();
        let mut d = TaskAdd::new(title, "a0");
        add(&mut d);
        self.did(Op::TaskAdd { id, d });
        id
    }

    fn folder(&mut self, name: &str, icon: Option<&str>) -> FolderId {
        let id = Ulid::generate();
        let d = FolderAdd {
            name: name.into(),
            order: "a0".into(),
            parent: None,
            icon: icon.map(str::to_owned),
            color: None,
            computer: None,
        };
        self.did(Op::FolderAdd { id, d });
        id
    }

    fn doc(&mut self, body: &str, beside: impl FnOnce(&mut DocAdd)) -> (Ulid, String) {
        let made = tisty_core::docs::create(&self.paths.docs(), &self.device, body).unwrap();
        let mut d = DocAdd {
            said: Some(Said::of(body)),
            file: made.id.clone(),
            order: "a0".into(),
            ..DocAdd::default()
        };
        beside(&mut d);
        let id = Ulid::generate();
        self.did(Op::DocAdd { id, d });
        (id, made.id)
    }

    fn file(&mut self, file: &str, print: &str) {
        let print = print.repeat(7)[..64].to_owned();
        self.did(Op::AttachKept {
            d: Held::of(file.into(), print, 4_096),
        });
    }

    fn session(&self) -> Mutex<Session> {
        tisty_core::links::kept_up(&self.paths, tisty_core::links::Round::Starting).unwrap();
        Mutex::new(Session::at(self.paths.clone()).unwrap())
    }
}

fn grant(id: &str, reach: Reach) -> Grant {
    Grant {
        id: id.to_owned(),
        required: false,
        reach,
        within: None,
    }
}

fn holding(who: &str, api: &str, granted: Vec<Grant>) -> Installed {
    Installed {
        id: who.to_owned(),
        name: "Brain".to_owned(),
        version: "1.0.0".to_owned(),
        api: api.to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Loose,
        sealed_by: None,
        declared: granted.clone(),
        granted,
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

fn everything() -> Vec<Grant> {
    ["tasks.read", "docs.read", "links.read"]
        .into_iter()
        .map(|one| grant(one, Reach::Everything))
        .collect()
}

fn reader(who: &str) -> Installed {
    holding(who, "1.1.0", everything())
}

fn asked(
    session: &Mutex<Session>,
    record: &Installed,
    method: Method,
    args: Value,
) -> Result<Value, Fault> {
    call_until(session, record, method, &args, &|| false)
}

fn network(session: &Mutex<Session>, record: &Installed, every: Value) -> Value {
    let args = json!({ "every": every });
    asked(session, record, Method::LinksGetNetwork, args).unwrap()
}

fn nodes(said: &Value) -> Vec<String> {
    let all = said["nodes"].as_array().unwrap();
    let mut out: Vec<String> = all
        .iter()
        .map(|one| one["id"].as_str().unwrap().to_owned())
        .collect();
    out.sort();
    out
}

fn sorted(all: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = all.iter().map(|one| (*one).to_owned()).collect();
    out.sort();
    out
}

struct Mixed {
    task: String,
    note: String,
    page: String,
}

fn mixed(library: &mut Library) -> Mixed {
    let task = library.task("Moving", |d| d.tags = vec![Tag::new("home").unwrap()]);
    library.file(MAP, "001a2b3c4d");
    let (up, note) = library.doc(&format!("# Plans\n\n![map]({MAP})\n"), |_| ());
    let (_, page) = library.doc("# Page\n", |d| d.page_of = Some(up));
    Mixed {
        task: task.to_string(),
        note,
        page,
    }
}

#[test]
fn only_the_kinds_asked_for_come_and_a_tag_or_a_file_only_beside_what_holds_it() {
    let tmp = tempfile::tempdir().unwrap();
    let mut library = Library::new(tmp.path());
    let Mixed { task, note, page } = mixed(&mut library);
    let session = library.session();
    let record = reader("network-kinds");
    let (task, note, page) = (task.as_str(), note.as_str(), page.as_str());

    let cases: [(Value, &[&str]); 9] = [
        (json!({}), &[task, note, page, "#home", MAP]),
        (json!({ "kinds": [] }), &[task, note, page, "#home", MAP]),
        (json!({ "kinds": ["task"] }), &[task]),
        (json!({ "kinds": ["doc"] }), &[note]),
        (json!({ "kinds": ["page"] }), &[page]),
        (json!({ "kinds": ["task", "tag"] }), &[task, "#home"]),
        (json!({ "kinds": ["doc", "file"] }), &[note, MAP]),
        (json!({ "kinds": ["tag", "file"] }), &[]),
        (
            json!({ "kinds": ["task", "doc", "page"] }),
            &[task, note, page],
        ),
    ];
    for (every, met) in cases {
        let said = network(&session, &record, every.clone());
        assert_eq!(nodes(&said), sorted(met), "{every}");
    }
}

#[test]
fn a_filter_of_documents_reads_their_headers_and_folders_and_leaves_the_tasks_be() {
    let tmp = tempfile::tempdir().unwrap();
    let mut library = Library::new(tmp.path());
    let task = library.task("Moving", |_| ()).to_string();
    let shelf = library.folder("Shelf", None);
    let (_, anas) = library.doc("---\nwho: ana\n---\n\n# Ana\n", |_| ());
    let (book, shelved) = library.doc("# Shelved\n", |d| d.folder = Some(shelf));
    let (_, page) = library.doc("# Page\n", |d| d.page_of = Some(book));
    let (shut, locked) = library.doc("# Locked\n", |_| ());
    library.doc("# Under lock\n", |d| d.page_of = Some(shut));
    library.did(Op::DocLock { id: shut });
    let session = library.session();
    let record = reader("network-docs");
    let met = |docs: Value| nodes(&network(&session, &record, json!({ "docs": docs })));
    let task = task.as_str();

    assert_eq!(
        met(json!({ "fields": { "who": "ana" } })),
        sorted(&[task, &anas])
    );
    assert_eq!(
        met(json!({ "folder": shelf.to_string() })),
        sorted(&[task, &shelved, &page])
    );
    assert_eq!(met(json!({ "parent": shelved })), sorted(&[task, &page]));
    for unfound in [locked.as_str(), "pc-99"] {
        assert_eq!(
            met(json!({ "parent": unfound })),
            sorted(&[task]),
            "{unfound}"
        );
    }
}

#[test]
fn a_folder_out_of_reach_holds_what_one_that_is_not_there_does() {
    let tmp = tempfile::tempdir().unwrap();
    let mut library = Library::new(tmp.path());
    let up = library.folder("Up", None);
    let inside = Ulid::generate();
    let d = FolderAdd {
        name: "Inside".into(),
        order: "a0".into(),
        parent: Some(up),
        icon: None,
        color: None,
        computer: None,
    };
    library.did(Op::FolderAdd { id: inside, d });
    let (_, seen) = library.doc("# Seen\n", |d| d.folder = Some(inside));
    let session = library.session();
    let record = holding(
        "network-inside",
        "1.1.0",
        vec![
            grant("links.read", Reach::Everything),
            grant("docs.read", Reach::Folder(inside.to_string())),
        ],
    );
    let met = |folder: Ulid| {
        let every = json!({ "docs": { "folder": folder.to_string() } });
        nodes(&network(&session, &record, every))
    };

    assert_eq!(met(inside), sorted(&[&seen]));
    assert_eq!(met(up), Vec::<String>::new());
    assert_eq!(met(Ulid::generate()), Vec::<String>::new());
}

#[test]
fn what_the_plugin_does_not_reach_never_comes_however_well_it_meets_the_filter() {
    let tmp = tempfile::tempdir().unwrap();
    let mut library = Library::new(tmp.path());
    let (home, work) = (library.list("Home"), library.list("Work"));
    let near = library.task("Near", |d| {
        d.list = Some(home);
        d.tags = vec![Tag::new("seen").unwrap()];
    });
    library.task("Far", |d| {
        d.list = Some(work);
        d.tags = vec![Tag::new("seen").unwrap(), Tag::new("unseen").unwrap()];
    });
    let (_, open) = library.doc("---\nwho: ana\n---\n\n# Open\n", |_| ());
    let (shut, _) = library.doc("---\nwho: ana\n---\n\n# Locked\n", |_| ());
    library.did(Op::DocLock { id: shut });
    let session = library.session();
    let only_home = holding(
        "network-reach",
        "1.1.0",
        vec![
            grant("tasks.read", Reach::List(home.to_string())),
            grant("docs.read", Reach::Everything),
            grant("links.read", Reach::Everything),
        ],
    );

    let said = network(
        &session,
        &only_home,
        json!({ "tasks": { "tags": ["seen"] }, "docs": { "fields": { "who": "ana" } } }),
    );

    assert_eq!(nodes(&said), sorted(&[&near.to_string(), &open, "#seen"]));
}

#[test]
fn a_task_that_does_not_meet_the_filter_takes_what_only_it_had() {
    let tmp = tempfile::tempdir().unwrap();
    let mut library = Library::new(tmp.path());
    let kept = library.task("Kept", |d| d.tags = vec![Tag::new("stays").unwrap()]);
    let dropped = library.task("Dropped", |d| {
        d.tags = vec![Tag::new("stays").unwrap(), Tag::new("goes").unwrap()];
    });
    library.file(MAP, "001a2b3c4d");
    library.file(PLAN, "005e6f7a8b");
    let (_, cited) = library.doc(&format!("# Cited\n\n![map]({MAP})\n"), |_| ());
    library.doc(&format!("# Words\n\n![plan]({PLAN})\n"), |d| {
        d.task_of = Some(dropped);
    });
    let session = library.session();
    let record = reader("network-tasks");
    let (kept, dropped) = (kept.to_string(), dropped.to_string());

    let all = network(&session, &record, json!({}));
    let narrowed = network(&session, &record, json!({ "tasks": { "tags": ["goes"] } }));
    let other = network(
        &session,
        &record,
        json!({ "tasks": { "priorities": ["do"] } }),
    );

    assert_eq!(
        nodes(&all),
        sorted(&[&kept, &dropped, &cited, "#stays", "#goes", MAP, PLAN])
    );
    assert_eq!(
        nodes(&narrowed),
        sorted(&[&dropped, &cited, "#stays", "#goes", MAP, PLAN])
    );
    assert_eq!(nodes(&other), sorted(&[&cited, MAP]));
}

#[test]
fn each_group_of_a_narrowed_network_says_whether_tisty_keeps_it_for_itself() {
    let tmp = tempfile::tempdir().unwrap();
    let mut library = Library::new(tmp.path());
    let home = library.list("Home");
    library.task("Moving", |d| d.list = Some(home));
    let agents = library.folder("AGENTS", Some("robot"));
    let shelf = library.folder("Shelf", None);
    library.folder("Empty", None);
    library.doc("# Rule\n", |d| d.folder = Some(agents));
    library.doc("# Shelved\n", |d| d.folder = Some(shelf));
    let session = library.session();
    let record = reader("network-groups");
    let groups = |said: &Value| -> BTreeMap<String, (bool, bool)> {
        let all = said["groups"].as_array().unwrap();
        all.iter()
            .map(|one| {
                let held = one["reserved"].as_bool().unwrap();
                let agents = one["agents"].as_bool().unwrap();
                (one["name"].as_str().unwrap().to_owned(), (held, agents))
            })
            .collect()
    };
    let expected = BTreeMap::from([
        ("AGENTS".to_owned(), (true, true)),
        ("Home".to_owned(), (false, false)),
        ("Shelf".to_owned(), (false, false)),
    ]);

    for args in [json!({}), json!({ "every": {} })] {
        let said = asked(&session, &record, Method::LinksGetNetwork, args.clone()).unwrap();
        assert_eq!(groups(&said), expected, "{args}");
    }
}

#[test]
fn a_plugin_made_for_the_first_minor_is_refused_every_and_told_no_groups() {
    let tmp = tempfile::tempdir().unwrap();
    let mut library = Library::new(tmp.path());
    let home = library.list("Home");
    library.task("Moving", |d| d.list = Some(home));
    let session = library.session();
    let record = holding("network-older", "1.0.0", everything());

    for (method, args) in [
        (Method::LinksGetNetwork, json!({ "every": {} })),
        (Method::TasksList, json!({ "every": {} })),
        (Method::TasksSearch, json!({ "query": "a", "every": {} })),
    ] {
        let got = asked(&session, &record, method, args).err();
        assert_eq!(got, Some(Fault::invalid("every")), "{method:?}");
    }
    let said = asked(&session, &record, Method::LinksGetNetwork, json!({})).unwrap();
    assert_eq!(said["nodes"].as_array().unwrap().len(), 1);
    assert_eq!(said["groups"], json!([]));
}

#[test]
fn a_plugin_made_for_the_first_minor_is_told_no_reminders_references_or_relations() {
    let tmp = tempfile::tempdir().unwrap();
    let mut library = Library::new(tmp.path());
    let task = library.task("Moving", |d| d.tags = vec![Tag::new("home").unwrap()]);
    library.did(Op::TaskRef {
        id: task,
        d: Refer {
            new: true,
            kind: Some("web".to_owned()),
            target: Some("https://example.com/a".to_owned()),
            ..Refer::to(Ulid::generate())
        },
    });
    let session = library.session();
    let older = holding("told-older", "1.0.0", everything());
    let newer = reader("told-newer");
    let args = json!({ "id": task.to_string() });
    let told = |record: &Installed, method| {
        let said = asked(&session, record, method, args.clone()).unwrap();
        assert!(said.is_object(), "{method:?}: {said}");
        said
    };

    let (old, new) = (
        told(&older, Method::TasksGet),
        told(&newer, Method::TasksGet),
    );
    for one in ["reminders", "references"] {
        assert!(new.get(one).is_some(), "{one}: {new}");
        assert!(old.get(one).is_none(), "{one}: {old}");
    }
    let (old, new) = (
        told(&older, Method::LinksGetCard),
        told(&newer, Method::LinksGetCard),
    );
    assert_eq!(new["relations"][0]["name"], "tagged");
    assert!(old.get("relations").is_none(), "{old}");
}
