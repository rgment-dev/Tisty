use tisty_core::event::{DocAdd, Said};
use tisty_core::{DeviceKind, Op, Paths};
use ulid::Ulid;

use super::*;

const PICTURE: &str = "attachments/foto-c187767d.bin";

fn session(kept: &tempfile::TempDir) -> (Session, DeviceId) {
    let paths = Paths::new(kept.path().join("data"), kept.path().join("config"));
    let mut session = Session::at(paths).unwrap();
    let here = session.config.device_id.clone();
    session
        .commit(Op::DeviceJoin {
            d: here.clone(),
            k: Some(DeviceKind::Machine),
            p: None,
        })
        .unwrap();
    (session, here)
}

fn filed(session: &mut Session, file: &str, body: &str) {
    session
        .commit(Op::DocAdd {
            id: Ulid::generate(),
            d: DocAdd {
                step_of: None,
                wrote: None,
                guest: false,
                sown: false,
                made: None,
                by: None,
                said: Some(Said::of(body)),
                file: file.to_string(),
                order: "a0".into(),
                folder: None,
                page_of: None,
                task_of: None,
                edited: None,
            },
        })
        .unwrap();
}

#[test]
fn a_damaged_document_is_told_by_its_title_and_by_the_computers_that_wrote_its_last_text() {
    let kept = tempfile::tempdir().unwrap();
    let (mut session, here) = session(&kept);
    filed(&mut session, "dev_a-0001", "# El plan\n\ncuerpo\n");

    let told = known(&session.state, "docs/dev_a-0001.md").unwrap();

    assert_eq!(told.name, "El plan");
    assert_eq!(told.on, [session.state.called(&here)]);
}

#[test]
fn a_damaged_attachment_is_told_by_its_name_and_by_the_computers_that_keep_it() {
    let kept = tempfile::tempdir().unwrap();
    let (mut session, here) = session(&kept);
    let sha256 = format!("00c187767d{}", "0".repeat(54));
    session
        .commit(Op::AttachKept {
            d: tisty_core::event::Held::of(PICTURE.into(), sha256, 3),
        })
        .unwrap();

    let told = known(&session.state, PICTURE).unwrap();

    assert_eq!(told.name, "foto-c187767d.bin");
    assert_eq!(told.on, [session.state.called(&here)]);
}

#[test]
fn what_the_log_no_longer_knows_is_not_told() {
    let kept = tempfile::tempdir().unwrap();
    let (session, _) = session(&kept);

    assert_eq!(known(&session.state, "docs/dev_a-0009.md"), None);
    assert_eq!(known(&session.state, PICTURE), None);
}

#[test]
fn a_cloud_is_asked_only_once_its_key_changed_or_it_was_decrypted() {
    let kept = tempfile::tempdir().unwrap();
    let (mut session, _) = session(&kept);
    let home = kept.path().join("cloud");
    let tree = tisty_carrier::mirrored_at(&home);
    std::fs::create_dir_all(&tree).unwrap();
    let asks = |session: &Session, word: &str| {
        std::fs::write(tree.join("tisty.toml"), word).unwrap();
        turned_once(session, &home)
    };

    assert!(!asks(&session, "shape = 3\n"));
    assert!(!asks(&session, "shape = 3\nsealed = \"one\"\n"));
    assert!(asks(
        &session,
        "shape = 3\nsealed = \"one.1\"\nsealing = \"rekey:resting\"\n"
    ));
    session
        .commit(Op::CloudSealed {
            s: "one".into(),
            k: None,
        })
        .unwrap();
    assert!(asks(&session, "shape = 3\n"));
}
