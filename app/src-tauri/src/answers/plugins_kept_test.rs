use std::collections::BTreeMap;

use serde_json::json;
use tisty_core::Paths;
use tisty_core::api::programs::plugin_data::Slot;
use tisty_plugin::trust::Provenance;

use super::*;

fn board(provenance: Provenance) -> Installed {
    Installed {
        id: "kanban-board".to_owned(),
        name: "Kanban".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.1.0".to_owned(),
        print: "abc".to_owned(),
        provenance,
        sealed_by: None,
        declared: Vec::new(),
        granted: Vec::new(),
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

fn keep(session: &mut Session, record: &Installed, drawer: &str, value: &str) {
    let slot = Slot {
        of: None,
        key: "column".to_owned(),
    };
    let by = session.store.device().clone();
    let asked = vec![(slot, Some(json!(value)))];
    let now = jiff::Timestamp::now();
    let ops = session
        .state
        .keeping(&by, now, &whose(record), drawer, asked)
        .unwrap();
    session.commit_all(ops).unwrap();
}

#[test]
fn what_it_keeps_is_counted_apart_and_only_its_own_drawer_is_let_go() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    let mut session = Session::at(paths).unwrap();
    let (mine, published) = (board(Provenance::Loose), board(Provenance::Listed));
    let nothing = kept(&session, &mine).unwrap();
    assert_eq!((nothing.here, nothing.synced), Default::default());

    let private = session.paths.private();
    let asked = crate::plugins::kept::own::Asked::set("zoom", json!(12)).unwrap();
    crate::plugins::kept::own::answered(&private, &mine.id, asked).unwrap();
    keep(&mut session, &mine, OWN, "doing");
    keep(&mut session, &mine, "mirror", "union");
    keep(&mut session, &published, OWN, "done");

    let said = kept(&session, &mine).unwrap();
    assert_eq!(said.here, Room { keys: 1, bytes: 6 });
    assert_eq!(said.synced, Room { keys: 1, bytes: 13 });
    assert_eq!((said.taken, said.most), (13, 1024 * 1024));

    let_go(&mut session, whose(&mine)).unwrap();
    assert_eq!(kept(&session, &mine).unwrap().synced, Room::default());
    assert_eq!(kept(&session, &mine).unwrap().here.keys, 1);
    assert_eq!(kept(&session, &published).unwrap().synced.keys, 1);
    let data = &session.state.plugin_data;
    assert_eq!(data.usage(&whose(&mine), "mirror").keys, 1);

    let writes = session.writes();
    let_go(&mut session, whose(&mine)).unwrap();
    assert_eq!(session.writes(), writes);
}

#[test]
fn what_one_installed_by_hand_saved_for_all_is_told_and_let_go_apart() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    let mut session = Session::at(paths).unwrap();
    let (mine, published) = (board(Provenance::Loose), board(Provenance::Listed));
    keep(&mut session, &mine, OWN, "doing");
    keep(&mut session, &mine, "mirror", "union");
    keep(&mut session, &published, OWN, "done");
    let told = |session: &Session, one| {
        let said = kept(session, one).unwrap();
        (said.synced.keys, said.by_hand.keys)
    };
    assert_eq!(told(&session, &published), (1, 1));
    assert_eq!(told(&session, &mine), (1, 0));
    assert!(by_hand(&mine).is_none());

    let_go(&mut session, whose(&published)).unwrap();
    assert_eq!(told(&session, &published), (0, 1));
    let_go(&mut session, by_hand(&published).unwrap()).unwrap();
    assert_eq!(told(&session, &published), (0, 0));
    let data = &session.state.plugin_data;
    assert_eq!(data.usage(&whose(&mine), "mirror").keys, 1);

    for (part, said) in [
        (Part::Here, "here"),
        (Part::Synced, "synced"),
        (Part::ByHand, "byHand"),
    ] {
        assert_eq!(serde_json::from_value::<Part>(json!(said)).unwrap(), part);
    }
}
