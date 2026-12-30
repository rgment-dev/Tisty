use super::*;
use crate::plugin_own;

const ID: &str = "kanban-board";

#[test]
fn it_is_known_of_the_one_that_talked_and_of_no_other() {
    let room = tempfile::tempdir().unwrap();
    assert!(!ever(room.path(), ID));

    keep(room.path(), ID).unwrap();
    keep(room.path(), ID).unwrap();

    assert!(ever(room.path(), ID));
    assert!(!ever(room.path(), "calendar-view"));
}

#[test]
fn it_goes_with_the_data_of_the_plugin_and_not_before() {
    let room = tempfile::tempdir().unwrap();
    let store = plugin_own::file(room.path(), ID);
    std::fs::create_dir_all(store.join("held")).unwrap();
    keep(room.path(), ID).unwrap();

    assert!(plugin_own::forget(room.path(), ID).is_err());
    assert!(ever(room.path(), ID));

    std::fs::remove_dir_all(&store).unwrap();
    plugin_own::forget(room.path(), ID).unwrap();
    assert!(!ever(room.path(), ID));
}

#[test]
fn it_is_where_leaving_this_computer_sweeps() {
    let paths = tisty_core::Paths::new("/data/Tisty", "/config/tisty");
    let at = mark(&paths.private(), ID);
    assert_eq!(at.parent(), Some(paths.plugins_that_talked().as_path()));
}

#[test]
fn one_that_cannot_be_kept_is_told() {
    let room = tempfile::tempdir().unwrap();
    std::fs::write(room.path().join(TALKED), b"in the way").unwrap();
    assert!(keep(room.path(), ID).is_err());
}

#[test]
fn one_talks_while_it_may_and_for_good_once_it_did() {
    let room = tempfile::tempdir().unwrap();
    let one = "it-may-talk-now";
    let holding = |granted: &[&str]| {
        let held: Vec<_> = granted
            .iter()
            .map(|id| serde_json::json!({ "id": id, "required": false, "reach": "everything" }))
            .collect();
        let record = serde_json::json!({
            "id": one, "name": "Kanban", "version": "1.0.0", "api": "1.1.0",
            "print": "abc", "provenance": "reviewed", "declared": held, "granted": held,
        });
        tisty_plugin::record::Installed::read(record.to_string().as_bytes()).unwrap()
    };
    let may = holding(&["talks.open"]);
    assert_eq!(
        talks(room.path(), &may),
        crate::plugin_docs::converses(&may)
    );
    assert!(!talks(room.path(), &holding(&["network.local"])));

    keep(room.path(), one).unwrap();

    assert!(talks(room.path(), &holding(&["network.local"])));
}

#[test]
fn it_is_known_at_once_and_after_tisty_starts_again_until_its_data_is_gone() {
    let room = tempfile::tempdir().unwrap();
    let id = "it-talked-once";
    assert!(!talked(id));

    keep(room.path(), id).unwrap();
    assert!(talked(id));
    known().these.remove(id);
    remembered(room.path());
    assert!(talked(id));

    forget(room.path(), id).unwrap();
    remembered(room.path());
    assert!(!talked(id));
}
