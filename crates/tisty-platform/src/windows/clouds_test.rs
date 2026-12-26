use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::{
    Drive, System, answered, asking, drive_of, lettered_at, letters_for, only, resilio_shares,
    shallowest, shared_as, stored_root, syncthing_folders,
};
use crate::CloudFolders;
use crate::contracts::clouds::cloud::{
    DRIVE, FILEN, ICLOUD, PCLOUD, PROTON, RESILIO, SYNC_COM, SYNCTHING, TRESORIT,
};

#[test]
fn a_share_is_away_and_a_local_disk_is_not() {
    assert!(System.away(Path::new(r"\\nas\tasks")));
    assert!(System.away(Path::new("//nas/tasks")));
    assert!(!System.away(Path::new(r"D:\tasks")));
}

#[test]
fn google_drive_comes_first_on_windows() {
    assert_eq!(System.ordered().first().map(|(key, _)| *key), Some(DRIVE));
}

#[test]
fn a_drive_letter_is_told_by_the_share_behind_it() {
    let tresorit = Path::new(
        r"\\?\UNC\tresoritdrive_0a1b2c.drive.tresorit.com\Tresorit Drive(0000AAAA-1111)\",
    );
    assert_eq!(
        shared_as(tresorit),
        Some((
            "tresoritdrive_0a1b2c.drive.tresorit.com".into(),
            "Tresorit Drive(0000AAAA-1111)".into()
        ))
    );
    assert_eq!(
        shared_as(Path::new(r"\\Filen\Filen\")),
        Some(("Filen".into(), "Filen".into()))
    );
    assert_eq!(shared_as(Path::new(r"\\?\C:\Users")), None);
    assert_eq!(shared_as(Path::new(r"D:\tasks")), None);
}

#[test]
fn the_folder_every_machine_shares_wins_over_other_computers() {
    let mine = PathBuf::from(r"C:\Users\ana\Proton Drive\ana\My files");
    let other = PathBuf::from(r"C:\Users\ana\Proton Drive\ana\Other computers\Laptop");
    assert_eq!(shallowest(vec![other, mine.clone()]), Some(mine));
    assert_eq!(shallowest(Vec::new()), None);
}

#[test]
fn the_new_clouds_are_offered_after_the_known_ones() {
    let keys: Vec<_> = System.ordered().into_iter().map(|(key, _)| key).collect();
    assert_eq!(
        &keys[4..],
        &[
            PROTON, TRESORIT, FILEN, PCLOUD, SYNC_COM, SYNCTHING, RESILIO
        ]
    );
}

#[test]
fn pcloud_is_on_the_letter_it_stored_and_nowhere_else() {
    assert_eq!(drive_of("Q:"), Some(PathBuf::from(r"Q:\")));
    assert_eq!(drive_of("q:\\"), Some(PathBuf::from(r"Q:\")));
    assert_eq!(drive_of(""), None);
    assert_eq!(drive_of("pCloud Drive"), None);
}

#[test]
fn pcloud_says_its_letter_in_its_own_settings() {
    let room = tempfile::tempdir().unwrap();
    let kept = room.path().join("data.db");
    let made = rusqlite::Connection::open(&kept).unwrap();
    made.execute_batch(
        "CREATE TABLE setting (id VARCHAR(16) PRIMARY KEY, value TEXT);
         INSERT INTO setting VALUES ('fsroot', 'R:');",
    )
    .unwrap();
    drop(made);

    assert_eq!(stored_root(&kept).as_deref(), Some("R:"));
    assert_eq!(stored_root(&room.path().join("missing.db")), None);
}

#[test]
fn syncthing_offers_only_folders_that_travel_both_ways() {
    let config = r#"<configuration version="52">
        <folder id="a" path="~\Shared" type="sendreceive"><device id="1"/><device id="2"/><paused>false</paused></folder>
        <folder id="b" path="D:\Plain"><device id="1"/><device id="2"/></folder>
        <folder id="c" path="D:\Alone" type="sendreceive"><device id="1"/></folder>
        <folder id="d" path="D:\Paused" type="sendreceive"><device id="1"/><device id="2"/><paused>true</paused></folder>
        <folder id="e" path="D:\Sent" type="sendonly"><device id="1"/><device id="2"/></folder>
        <folder id="f" path="D:\Sealed" type="receiveencrypted"><device id="1"/><device id="2"/></folder>
        <defaults><folder id="" path="~"><device id="1"/><device id="2"/></folder></defaults>
    </configuration>"#;
    let home = Path::new(r"C:\Users\ana");

    assert_eq!(
        syncthing_folders(config, home),
        [
            PathBuf::from(r"C:\Users\ana\Shared"),
            PathBuf::from(r"D:\Plain")
        ]
    );
    assert!(syncthing_folders("not xml", home).is_empty());
}

#[test]
fn resilio_offers_a_share_and_never_the_folder_around_it() {
    let room = tempfile::tempdir().unwrap();
    let share = room.path().join("Tasks");
    std::fs::create_dir_all(share.join(".sync")).unwrap();
    std::fs::write(share.join(".sync").join("ID"), "x").unwrap();
    std::fs::create_dir_all(room.path().join("Loose")).unwrap();

    assert_eq!(resilio_shares(room.path()), [share]);
    assert!(resilio_shares(&room.path().join("missing")).is_empty());
}

#[test]
fn with_several_folders_none_is_chosen_for_the_person() {
    let room = tempfile::tempdir().unwrap();
    let (one, other) = (room.path().join("one"), room.path().join("other"));
    std::fs::create_dir_all(&one).unwrap();

    assert_eq!(only(vec![one.clone(), other.clone()]), Some(one.clone()));
    std::fs::create_dir_all(&other).unwrap();
    assert_eq!(only(vec![one, other]), None);
    assert_eq!(only(Vec::new()), None);
}

#[test]
fn a_drive_that_never_answers_holds_back_nobody() {
    let (release, stuck) = mpsc::channel::<()>();
    let stuck = std::sync::Mutex::new(Some(stuck));
    let heard = asking((0..3).map(|one| {
        let stuck = (one == 1).then(|| stuck.lock().unwrap().take()).flatten();
        move || {
            if let Some(stuck) = stuck {
                let _ = stuck.recv();
            }
            one
        }
    }));

    let started = Instant::now();
    let mut said = answered(&heard, started + Duration::from_millis(500));
    said.sort();

    assert_eq!(said, [0, 2]);
    assert!(started.elapsed() < Duration::from_secs(5));
    drop(release);
}

#[test]
fn one_look_at_the_drives_tells_every_cloud_with_a_letter() {
    let drive = |root: &str, share: Option<(&str, &str)>, google: Option<&str>| Drive {
        root: root.into(),
        share: share.map(|(server, share)| (server.into(), share.into())),
        google: google.map(PathBuf::from),
    };
    let drives = [
        drive(r"C:\", None, None),
        drive(r"G:\", None, Some(r"G:\My Drive")),
        drive(r"N:\", Some(("nas", "Filen")), None),
        drive(
            r"T:\",
            Some(("one_0a.drive.tresorit.com", "Tresorit")),
            None,
        ),
        drive(r"X:\", Some(("filen", "filen")), None),
    ];

    assert_eq!(lettered_at(DRIVE, &drives), Some(r"G:\My Drive".into()));
    assert_eq!(lettered_at(TRESORIT, &drives), Some(r"T:\".into()));
    assert_eq!(lettered_at(FILEN, &drives), Some(r"X:\".into()));
    assert_eq!(lettered_at(PCLOUD, &drives), None);
    assert_eq!(lettered_at(FILEN, &drives[..4]), None);
}

#[test]
fn who_keeps_a_folder_is_asked_only_of_the_drive_it_is_on() {
    assert_eq!(letters_for(Some(Path::new(r"c:\Users\ana"))), *b"C");
    assert_eq!(letters_for(Some(Path::new(r"\\?\T:\Tisty"))), *b"T");
    assert!(letters_for(Some(Path::new(r"\\nas\tasks"))).is_empty());
    assert!(letters_for(Some(Path::new(r"tasks"))).is_empty());
    assert_eq!(letters_for(None).len(), 24);
}

#[test]
fn asking_for_all_at_once_keeps_the_order_they_are_listed_in() {
    let room = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(room.path().join("iCloudDrive")).unwrap();

    let all = System.all_found(room.path(), None);
    let listed: Vec<_> = all.iter().map(|(key, named, _)| (*key, *named)).collect();
    let icloud = all.iter().find(|(key, ..)| *key == ICLOUD);

    assert_eq!(listed, System.ordered());
    assert_eq!(
        icloud.and_then(|(.., at)| at.clone()),
        Some(room.path().join("iCloudDrive"))
    );
}
