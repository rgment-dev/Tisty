use std::path::{Path, PathBuf};

use super::*;

fn sources(under: &Path, into: &mut Vec<PathBuf>) {
    for one in std::fs::read_dir(under).unwrap().flatten() {
        let at = one.path();
        if at.is_dir() {
            sources(&at, into);
        } else if at.extension().is_some_and(|kind| kind == "rs")
            && !at.to_string_lossy().ends_with("_test.rs")
        {
            into.push(at);
        }
    }
}

// Files that say `what`, by name, so a new way into a cloud is seen the day it is written.
fn saying(what: &str) -> Vec<String> {
    let mut all = Vec::new();
    sources(
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")),
        &mut all,
    );
    let mut found: Vec<String> = all
        .into_iter()
        .filter(|at| std::fs::read_to_string(at).unwrap().contains(what))
        .map(|at| at.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    found.sort();
    found
}

#[test]
fn a_cloud_is_opened_in_one_place_and_the_leave_to_write_in_the_clear_given_in_one() {
    assert_eq!(saying("Cloud::over("), ["reaching.rs"]);
    assert_eq!(saying("InTheClear { at"), ["keying.rs"]);
    assert_eq!(
        saying("plain_at("),
        ["handed.rs", "reaching.rs", "sealing.rs"]
    );
}

fn a_session() -> (tempfile::TempDir, Session) {
    let home = tempfile::tempdir().unwrap();
    let paths = Paths::new(home.path().join("data"), home.path().join("config"));
    let mut session = Session::at(paths).unwrap();
    session.take_a_seat().unwrap();
    (home, session)
}

fn somewhere() -> CloudAt {
    CloudAt {
        provider: "webdav".into(),
        account: "https://ana@cloud.example.com/dav/".into(),
        email: "ana@cloud.example.com".into(),
    }
}

fn allowed(session: &Session) -> bool {
    in_the_clear(session, &somewhere(), None).is_some()
}

fn ours(session: &Session) -> String {
    tisty_core::store::identity(session.paths.store()).unwrap()
}

#[test]
fn a_machine_that_never_knew_a_seal_may_write_in_the_clear() {
    let (_home, session) = a_session();

    assert!(allowed(&session));
    assert!(expected(&session).is_none());
}

#[test]
fn what_is_written_down_here_is_enough_to_refuse_and_a_later_word_of_the_log_undoes_it() {
    let (_home, mut session) = a_session();
    let cloud = ours(&session);
    noted(&session.paths, &cloud, "its-key", now() - 60);

    assert!(!allowed(&session));
    assert_eq!(expected(&session).unwrap().named, "its-key");

    session
        .commit(tisty_core::Op::CloudSealed { s: cloud, k: None })
        .unwrap();
    assert!(allowed(&session));
}

#[test]
fn a_seal_of_a_store_no_longer_kept_here_holds_nobody_back() {
    let (_home, session) = a_session();
    noted(&session.paths, "a_store_long_gone", "its-key", now());

    assert!(allowed(&session));
}

#[test]
fn what_was_written_down_and_does_not_read_is_never_taken_for_nothing() {
    let (_home, session) = a_session();
    ours(&session);
    let at = session.paths.private().join(KNOWN);
    std::fs::create_dir_all(session.paths.private()).unwrap();
    std::fs::write(&at, b"half a li").unwrap();

    assert!(!allowed(&session));

    noted(&session.paths, &ours(&session), "its-key", now());
    assert_eq!(expected(&session).unwrap().named, "its-key");
}

#[test]
fn what_does_not_read_is_undone_by_a_later_word_that_the_cloud_is_plain() {
    let (_home, mut session) = a_session();
    let cloud = ours(&session);
    std::fs::create_dir_all(session.paths.private()).unwrap();
    std::fs::write(session.paths.private().join(KNOWN), b"half a li").unwrap();
    assert!(!allowed(&session));

    session
        .commit(tisty_core::Op::CloudSealed { s: cloud, k: None })
        .unwrap();

    assert!(allowed(&session));
}

#[test]
fn a_cloud_is_never_written_down_as_sealed_earlier_nor_with_less_of_a_name() {
    let (_home, session) = a_session();
    let cloud = ours(&session);
    noted(&session.paths, &cloud, "its-key", 200);
    noted(&session.paths, &cloud, "", 300);
    noted(&session.paths, &cloud, "its-key", 100);

    let one = expected(&session).unwrap();
    assert_eq!((one.named.as_str(), one.at), ("its-key", 300));
}

fn logged(session: &mut Session, cloud: &str, named: &str) {
    session
        .commit(tisty_core::Op::CloudSealed {
            s: cloud.to_string(),
            k: Some(named.to_string()),
        })
        .unwrap();
}

#[test]
fn between_the_log_and_what_is_written_down_here_the_later_key_is_the_one_known() {
    for (log, here, known) in [
        ("its-key", "1.its-key", "1.its-key"),
        ("1.its-key", "2.its-key", "2.its-key"),
        ("2.its-key", "1.its-key", "2.its-key"),
        ("its-key", "another", "its-key"),
        ("1.its-key", "1.another", "1.its-key"),
    ] {
        let (_home, mut session) = a_session();
        let cloud = ours(&session);
        logged(&mut session, &cloud, log);
        noted(&session.paths, &cloud, here, 100);

        assert_eq!(said_of(&session, &cloud).unwrap().0, known, "{log} {here}");
        assert_eq!(expected(&session).unwrap().named, known, "{log} {here}");
        let turned = turn_named(known).unwrap();
        assert_eq!(turn_known(&session, &cloud), turned);
    }
}

#[test]
fn a_cloud_is_never_written_down_with_a_key_from_before() {
    let (_home, session) = a_session();
    let cloud = ours(&session);
    noted(&session.paths, &cloud, "1.its-key", 100);
    noted(&session.paths, &cloud, "its-key", 200);

    let one = expected(&session).unwrap();
    assert_eq!((one.named.as_str(), one.at), ("1.its-key", 200));

    noted(&session.paths, &cloud, "2.its-key", 150);
    assert_eq!(expected(&session).unwrap().named, "2.its-key");
}

#[test]
fn a_leave_covers_only_the_account_it_was_given_for() {
    let (_home, session) = a_session();
    let clear = in_the_clear(&session, &somewhere(), None).unwrap();
    let other = CloudAt {
        account: "https://ana@otra.example.com/dav/".into(),
        ..somewhere()
    };

    assert!(clear.covers(&somewhere()));
    assert!(!clear.covers(&other));
}

// A computer that syncs with that cloud, whose log never heard that it is sealed.
fn says(session: &mut Session, word: &str) {
    session
        .keep(|config| config.sync = Some(tisty_core::config::Sync::cloud(somewhere())))
        .unwrap();
    let mirror = tisty_carrier::mirrored_at(&session.reach.home_of(&somewhere()));
    std::fs::create_dir_all(&mirror).unwrap();
    std::fs::write(mirror.join(tisty_carrier::NAMED), word).unwrap();
}

#[test]
fn a_cloud_going_from_one_key_to_the_next_never_gives_leave_to_write_in_the_clear() {
    let (_home, mut session) = a_session();
    says(&mut session, "shape = 3\n");
    assert!(allowed(&session));
    let cloud = ours(&session);

    for step in ["copying:dev_b:1", "closed:dev_b:1", "resting"] {
        let word = format!("shape = 3\nsealed = \"{cloud}\"\nsealing = \"rekey:{step}\"\n");
        says(&mut session, &word);

        assert!(!allowed(&session), "{step}");
        assert_eq!(sealed_now(&session), Some(cloud.clone()), "{step}");
    }
}
