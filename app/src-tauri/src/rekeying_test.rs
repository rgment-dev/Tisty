use std::path::PathBuf;

use super::*;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use tisty_core::config::Sync;
use tisty_core::{DeviceId, DeviceKind, Op, Paths};
use tisty_share_proto::seed::Seed;

fn at() -> CloudAt {
    CloudAt {
        provider: tisty_core::config::WEBDAV.into(),
        account: "https://ana@cloud.example.com/dav/Tisty/".into(),
        email: "ana@cloud.example.com".into(),
    }
}

fn opened(kept: &tempfile::TempDir) -> Mutex<Session> {
    let paths = Paths::new(kept.path().join("data"), kept.path().join("config"));
    let mut session = Session::at(paths).unwrap();
    let here = session.config.device_id.clone();
    session
        .commit(Op::DeviceJoin {
            d: here,
            k: Some(DeviceKind::Machine),
            p: None,
        })
        .unwrap();
    session.config.sync = Some(Sync::Cloud(at()));
    Mutex::new(session)
}

fn seed(n: u8) -> Seed {
    Seed::from_bytes(&[n; 32])
}

fn home_of(session: &Mutex<Session>) -> PathBuf {
    held(session).reach.home_of(&at())
}

fn heard_word(session: &Mutex<Session>, word: &str) {
    let tree = tisty_carrier::mirrored_at(&home_of(session));
    std::fs::create_dir_all(&tree).unwrap();
    std::fs::write(tree.join("tisty.toml"), word).unwrap();
}

fn first_word(cloud: &str) -> String {
    format!("shape = 3\nneeds = \"1.35.0\"\nsealed = \"{cloud}\"\n")
}

fn turned_word(cloud: &str) -> String {
    format!("shape = 3\nneeds = \"1.35.0\"\nsealed = \"{cloud}.1\"\nsealing = \"rekey:resting\"\n")
}

fn keyed_turn(session: &Mutex<Session>) -> Option<u32> {
    held(session).reach.keyed().map(|one| one.key.turned())
}

fn phrase_kept(store: &str, seed: &Seed) {
    let said = URL_SAFE_NO_PAD.encode(seed.to_bytes().as_ref());
    crate::reaching::seed_secrets(&format!("identity-{store}"))
        .unwrap()
        .write("seed", &said)
        .unwrap();
}

fn drops(session: &Mutex<Session>) -> bool {
    tauri::async_runtime::block_on(dropped(session))
}

#[test]
fn a_machine_that_held_the_first_key_and_hears_the_cloud_went_on_says_it_dropped_it() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    let cloud = tisty_core::store::peek_identity(held(&session).paths.store()).unwrap();
    crate::handed::keep(&cloud, &CloudKey::of(&seed(7))).unwrap();
    held(&session).config.key_handed = Some(cloud.clone());
    heard_word(&session, &first_word(&cloud));
    assert!(!drops(&session));
    assert_eq!(keyed_turn(&session), Some(0));

    heard_word(&session, &turned_word(&cloud));

    assert!(drops(&session));
    assert_eq!(keyed_turn(&session), None);
}

#[test]
fn a_machine_that_held_no_key_drops_none() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    heard_word(&session, &turned_word("cloud_one"));

    assert!(!drops(&session));
}

#[test]
fn a_machine_with_the_phrase_whose_log_names_the_next_key_goes_on_to_it_without_dropping_any() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    let cloud = tisty_core::store::peek_identity(held(&session).paths.store()).unwrap();
    crate::identity::begun(&mut held(&session), &seed(7)).unwrap();
    phrase_kept(&cloud, &seed(7));
    heard_word(&session, &first_word(&cloud));
    drops(&session);
    assert_eq!(keyed_turn(&session), Some(0));
    let next = CloudKey::of_turn(&seed(7), 1);
    held(&session)
        .commit(Op::CloudSealed {
            s: cloud.clone(),
            k: Some(next.named_for(&cloud)),
        })
        .unwrap();
    heard_word(&session, &turned_word(&cloud));

    assert!(!drops(&session));
    assert_eq!(keyed_turn(&session), Some(1));
}

fn joined(session: &Mutex<Session>, device: &str) -> DeviceId {
    let device = DeviceId(device.into());
    held(session)
        .commit(Op::DeviceJoin {
            d: device.clone(),
            k: Some(DeviceKind::Machine),
            p: None,
        })
        .unwrap();
    device
}

fn assisted(session: &Mutex<Session>, device: &str) -> DeviceId {
    let device = joined(session, device);
    Arc::make_mut(&mut held(session).state)
        .assistants
        .insert(device.clone());
    device
}

fn removed(session: &Mutex<Session>, device: DeviceId) {
    held(session)
        .commit(Op::DeviceRemove { d: device })
        .unwrap();
}

#[test]
fn turning_the_key_is_worth_it_only_once_another_computer_was_let_in() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    assert!(!worth_it(&held(&session)));

    let assistant = assisted(&session, "agent_aa");
    assert!(!worth_it(&held(&session)), "an assistant counted");
    removed(&session, assistant);
    assert!(!worth_it(&held(&session)), "a dropped assistant counted");

    let other = joined(&session, "dev_zz");
    assert!(worth_it(&held(&session)));

    removed(&session, other);
    assert!(
        worth_it(&held(&session)),
        "a computer let in once was forgotten"
    );
}

#[test]
fn a_key_turns_only_once_every_computer_knows_how_and_the_plain_copy_is_wiped() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    let other = joined(&session, "dev_zz");
    let home = home_of(&session);
    heard_word(&session, &first_word("cloud_one"));
    let runs = |release: &str| {
        Arc::make_mut(&mut held(&session).state)
            .runs
            .insert(other.clone(), release.to_string());
    };
    let asked = || turning_from(&held(&session), &home).map_err(|refusal| refusal.code);

    runs("1.60.0");
    assert_eq!(asked(), Err("sealingBehind"));

    runs(tisty_carrier::REKEYS);
    assert_eq!(asked(), Err("sealingPlainFirst"));

    std::fs::write(home.join("plain-wiped"), "cloud_two").unwrap();
    assert_eq!(asked(), Err("sealingPlainFirst"));

    for said in ["cloud_one", "cloud_one\n3"] {
        std::fs::write(home.join("plain-wiped"), said).unwrap();
        assert_eq!(asked(), Ok(SealedAs::of("cloud_one", 0)), "{said}");
    }
}

#[test]
fn a_candidate_from_before_keys_turned_is_behind_though_its_numbers_are_those_of_the_release() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    let other = joined(&session, "dev_zz");
    let assistant = assisted(&session, "agent_aa");
    let behind = |release: &str| {
        let mut session = held(&session);
        let here = session.config.device_id.clone();
        for device in [&other, &assistant, &here] {
            Arc::make_mut(&mut session.state)
                .runs
                .insert(device.clone(), release.to_string());
        }
        (
            behind_a_rekey(&session),
            crate::sealing::behind(&session, tisty_carrier::TURNS),
        )
    };
    let named = vec![held(&session).state.called(&other)];

    for early in ["1.60.0", "1.61.0-rc.1", "1.61.0-rc.2", "1.61.0-rc.2+abc"] {
        assert_eq!(behind(early), (named.clone(), Vec::new()), "{early}");
    }
    for able in ["1.61.0-rc.3", "1.61.0-rc.10", "1.61.0", "1.62.0-rc.1"] {
        assert_eq!(behind(able), (Vec::new(), Vec::new()), "{able}");
    }
}

#[test]
fn what_is_left_of_the_copy_before_is_answered_only_for_the_very_word_it_was_heard_under() {
    let turns = Turns::default();
    let heard = SealedAs::of("cloud_one", 1);
    assert_eq!(left_heard(&turns, &heard), None);

    heard_left(&turns, heard.clone(), 3);

    assert_eq!(left_heard(&turns, &heard), Some(3));
    assert_eq!(left_heard(&turns, &SealedAs::of("cloud_one", 0)), None);
    assert_eq!(left_heard(&turns, &SealedAs::of("cloud_two", 1)), None);
}
