use serde_json::json;
use tisty_core::event::{DocAdd, FolderAdd, Said};
use tisty_core::{Op, Paths};
use ulid::Ulid;

use super::*;
use crate::housed::Housed;

struct Room {
    session: Housed<Mutex<Session>>,
}

impl Room {
    fn new() -> Self {
        let session = Housed::new(|at| {
            let paths = Paths::new(at.join("data"), at.join("config"));
            std::fs::create_dir_all(paths.docs()).unwrap();
            Mutex::new(Session::at(paths).unwrap())
        });
        Self { session }
    }

    fn folder(&self) -> Ulid {
        let id = Ulid::generate();
        let d = FolderAdd {
            name: "Work".into(),
            order: "a0".into(),
            parent: None,
            icon: None,
            color: None,
            computer: None,
        };
        held(&self.session).commit(Op::FolderAdd { id, d }).unwrap();
        id
    }

    fn doc(&self, folder: Option<Ulid>) -> String {
        let mut now = held(&self.session);
        let body = "# One\n";
        let made =
            tisty_core::docs::create(&now.paths.docs(), &now.config.device_id, body).unwrap();
        let d = DocAdd {
            file: made.id.clone(),
            order: made.id.clone(),
            said: Some(Said::of(body)),
            folder,
            ..DocAdd::default()
        };
        now.commit(Op::DocAdd {
            id: Ulid::generate(),
            d,
        })
        .unwrap();
        made.id
    }

    fn sets(&self, record: &Installed, doc: &str, way: &str) -> Fault {
        let args = json!({ "mirrors": [
            { "from": { "things": [{ "doc": doc }] }, "to": [{ "place": "inbox" }], "way": way },
        ] });
        let why = set(&self.session, record, &args).unwrap_err();
        assert_eq!(held(&self.session).state.mirrors().count(), 0);
        why
    }
}

fn holding(granted: Value) -> Installed {
    let record = json!({
        "id": "one.example", "name": "One", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "reviewed", "declared": granted, "granted": granted,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

fn whole(id: &str) -> Value {
    json!({ "id": id, "required": false, "reach": "everything" })
}

#[test]
fn nothing_opens_while_its_permission_waits() {
    let room = Room::new();
    let doc = room.doc(None);
    let record = holding(json!([whole("mirror.out"), whole("mirror.in")]));
    for way in ["out", "in", "both"] {
        let why = room.sets(&record, &doc, way);
        assert_eq!(why.why, Refused::Denied, "{way}");
    }
}

#[test]
fn a_document_the_plugin_does_not_reach_is_as_if_it_were_not_there() {
    let room = Room::new();
    let (mine, other) = (room.folder(), room.folder());
    let (near, far) = (room.doc(Some(mine)), room.doc(Some(other)));
    let within =
        |id: &str| json!({ "id": id, "required": false, "reach": { "folder": mine.to_string() } });
    let narrowed = holding(json!([within("docs.write")]));
    let reads_less = holding(json!([whole("docs.write"), within("docs.read")]));
    let now = held(&room.session);
    let reaches = |record: &Installed, id: &str| {
        let kept = doc_named(&now.state, id).unwrap();
        reached(&now.state, record, kept, "docs.write")
    };
    for record in [&narrowed, &reads_less] {
        assert!(reaches(record, &near) && !reaches(record, &far));
    }
    assert!(reaches(&holding(json!([whole("docs.write")])), &far));
}

#[test]
fn a_key_of_its_own_needs_the_permission_that_keeps_it_and_something_in_it() {
    let room = Room::new();
    let record = holding(json!([whole("store.own")]));
    let private = held(&room.session).paths.private();
    let set = crate::plugin_own::Asked::set("entry", json!("words")).unwrap();
    crate::plugin_own::answered(&private, &record.id, set).unwrap();
    let now = held(&room.session);
    assert!(store::keeps(&now, &record, "entry").unwrap());
    assert!(!store::keeps(&now, &record, "another").unwrap());
    let without = holding(json!([whole("mirror.out")]));
    let why = store::keeps(&now, &without, "entry").unwrap_err().why;
    assert!(
        matches!(why, Refused::Denied | Refused::Lacks(_)),
        "{why:?}"
    );
}
