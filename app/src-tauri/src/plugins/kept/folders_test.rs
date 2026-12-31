use super::testing::{record, room};
use super::*;
use crate::plugins::kept::own::unread;

#[test]
fn a_plugin_taken_away_is_forgotten_and_only_that_one() {
    let mut room = room();
    let kitchen = room.folder("Kitchen", None);
    let work = room.folder("Work", None);
    room.choose(kitchen, Some("recipes")).unwrap();
    room.choose(work, Some("clients")).unwrap();

    crate::plugins::running::installing::removed(&room.paths, &record("recipes")).unwrap();

    let chosen = Chosen::read(&room.paths.private());
    assert_eq!(
        chosen.folders,
        BTreeMap::from([(work, Some("clients".to_owned()))])
    );
    assert_eq!(room.shows(kitchen), None);
}

#[test]
fn a_file_nobody_can_read_says_nothing_and_is_written_whole_again() {
    let mut room = room();
    let work = room.folder("Work", None);
    std::fs::create_dir_all(room.paths.private()).unwrap();
    std::fs::write(room.paths.private().join(FILE), b"{ not json").unwrap();

    assert_eq!(room.shows(work), None);
    room.choose(work, Some("clients")).unwrap();
    assert_eq!(room.shows(work).as_deref(), Some("clients"));
    let kept = std::fs::read(unread(&room.paths.private().join(FILE))).unwrap();
    assert_eq!(kept, b"{ not json");
}

#[test]
fn what_a_later_tisty_says_besides_stays_when_a_folder_changes() {
    let mut room = room();
    let work = room.folder("Work", None);
    std::fs::create_dir_all(room.paths.private()).unwrap();
    let file = room.paths.private().join(FILE);
    std::fs::write(
        &file,
        br#"{ "folders": {}, "kinds": { "note": "clients" } }"#,
    )
    .unwrap();

    room.choose(work, Some("clients")).unwrap();
    let said: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(said["kinds"]["note"], "clients");
    assert_eq!(room.shows(work).as_deref(), Some("clients"));
    assert!(!unread(&file).exists());
}

#[test]
fn a_file_that_cannot_be_read_now_is_not_written_over() {
    let mut room = room();
    let work = room.folder("Work", None);
    let file = room.paths.private().join(FILE);
    std::fs::create_dir_all(&file).unwrap();

    assert!(room.choose(work, Some("clients")).is_err());
    assert_eq!(room.shows(work), None);
    assert!(file.is_dir());
}
