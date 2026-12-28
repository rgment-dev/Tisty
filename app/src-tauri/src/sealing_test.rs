use super::*;
use crate::handed::tests::Shelf;
use tisty_core::config::Sync;
use tisty_core::paths::Paths;
use tisty_share_proto::seed::Seed;

fn claimed_at(secs_ago: u64) -> String {
    let at = tisty_carrier::policy::now().saturating_sub(secs_ago) as u128 * 1_000_000_000;
    format!("shape = 3\nsealing = \"copying:seal:dev_b:{at}\"\n")
}

#[test]
fn a_claim_stands_still_from_its_nonce_or_from_its_last_stir() {
    let idle = |word: &str| tisty_carrier::idle_for(word);
    let old = claimed_at(ORPHANED_AFTER + 60);
    assert!(idle(&claimed_at(60)).is_some_and(|idle| idle < ORPHANED_AFTER));
    assert!(idle(&old).is_some_and(|idle| idle >= ORPHANED_AFTER));
    let stirred = format!(
        "{old}sealing_stirred = {}\n",
        tisty_carrier::policy::now() - 60
    );
    assert!(idle(&stirred).is_some_and(|idle| idle < ORPHANED_AFTER));
    assert_eq!(idle("shape = 3\n"), None);
}

#[test]
fn a_turn_moves_only_while_it_carries_files_and_not_while_it_stands_or_waits() {
    let said = |stopped, waiting| Told {
        turn: "rekey",
        step: "copying",
        done: 1,
        left: 2,
        refused: 0,
        damaged: 0,
        stopped,
        why: None,
        about: None,
        missing: Vec::new(),
        unread: None,
        waiting,
    };
    let turns = Turns::default();
    assert!(!turns.moving());
    for (told, moving) in [
        (said(false, None), true),
        (said(true, None), false),
        (said(false, Some("offline")), false),
    ] {
        *turns.last.lock().unwrap() = Some(told);
        assert_eq!(turns.moving(), moving);
    }
    turns.wiping.store(true, Ordering::Release);
    assert!(turns.moving());
}

#[test]
fn this_machine_is_never_waited_for_and_one_on_an_old_release_is() {
    let kept = tempfile::tempdir().unwrap();
    let paths = Paths::new(kept.path().join("data"), kept.path().join("config"));
    let mut session = Session::at(paths).unwrap();
    let here = session.config.device_id.clone();
    let other = tisty_core::DeviceId("dev_zz".into());
    for device in [here.clone(), other.clone()] {
        session
            .commit(Op::DeviceJoin {
                d: device,
                k: Some(tisty_core::DeviceKind::Machine),
                p: None,
            })
            .unwrap();
    }

    let waited = behind(&session, tisty_carrier::TURNS);

    assert_eq!(waited, vec![tisty_core::config::nicknamed(&other.0)]);
}

#[test]
fn a_wait_says_whether_the_way_is_cut_blocked_or_the_cloud_asked_for_it() {
    let cut = Hitch::Unreachable(None, "no route".into());
    let filtered = Hitch::Unreachable(Some(tisty_carrier::Cause::Filtered), "tls".into());
    let asked = Hitch::Limited {
        wait: Duration::from_secs(3),
    };

    assert_eq!(waiting_on(&cut), "offline");
    assert_eq!(waiting_on(&filtered), "filtered");
    assert_eq!(waiting_on(&asked), "cloud");
    assert_eq!(
        waiting_on(&Hitch::Busy {
            wait: Duration::from_secs(5)
        }),
        "busy"
    );
    assert_eq!(waiting_on(&Hitch::Spent), "budget");
}

#[test]
fn an_old_copy_is_left_until_this_computer_wiped_it_for_this_cloud() {
    let home = tempfile::tempdir().unwrap();
    assert!(plain_left(home.path(), "cloud-a"));
    std::fs::write(home.path().join(PLAIN_WIPED), "cloud-a").unwrap();
    assert!(!plain_left(home.path(), "cloud-a"));
    assert!(plain_left(home.path(), "cloud-b"));
    assert_eq!(plain_kept(home.path(), "cloud-b"), None);
}

#[test]
fn a_wipe_remembers_how_much_it_had_to_leave_unencrypted() {
    let home = tempfile::tempdir().unwrap();
    let at = home.path().join(PLAIN_WIPED);
    assert_eq!(plain_kept(home.path(), "cloud-a"), None);

    mark_wiped(&at, "cloud-a", 3);
    assert_eq!(plain_kept(home.path(), "cloud-a"), Some(3));
    assert!(plain_left(home.path(), "cloud-a"));
    assert_eq!(plain_kept(home.path(), "cloud-b"), None);

    mark_wiped(&at, "cloud-a", 0);
    assert_eq!(std::fs::read_to_string(&at).unwrap(), "cloud-a");
    assert!(!plain_left(home.path(), "cloud-a"));

    std::fs::write(&at, "cloud-a\nmany").unwrap();
    assert_eq!(plain_kept(home.path(), "cloud-a"), None);
}

#[test]
fn what_a_wipe_leaves_holds_the_key_back_only_while_a_computer_wrote_late() {
    let home = tempfile::tempdir().unwrap();
    let after = |left, late| {
        let gone = 1;
        remembered(
            home.path(),
            "cloud-a",
            &tisty_carrier::Wiped { gone, left, late },
        );
        plain_kept(home.path(), "cloud-a")
    };

    assert_eq!(after(2, false), Some(2));
    assert_eq!(after(2, true), None);
    assert_eq!(after(0, false), Some(0));
}

#[test]
fn a_cloud_sealed_again_never_takes_a_turn_before_the_one_the_log_names() {
    let asked = |logged: Option<&CloudKey>| {
        let home = tempfile::tempdir().unwrap();
        let plain: Arc<dyn Remote> = Arc::new(Shelf::default());
        let word = home.path().join("word");
        std::fs::write(&word, "shape = 3\n").unwrap();
        plain
            .put(tisty_carrier::NAMED, &word, tisty_carrier::Expect::Any)
            .unwrap();
        turn_to_seal((plain, home.path().to_path_buf(), "cloud-a".into()), logged).unwrap()
    };

    assert_eq!(asked(None), 0);
    let logged = CloudKey::of_turn(&Seed::from_bytes(&[7; 32]), 1);
    assert_eq!(asked(Some(&logged)), 1);
}

#[test]
fn a_cloud_that_took_another_key_is_never_turned_back_to_the_clear() {
    let kept = tempfile::tempdir().unwrap();
    let paths = Paths::new(kept.path().join("data"), kept.path().join("config"));
    let mut session = Session::at(paths).unwrap();
    session.config.sync = Some(Sync::Cloud(CloudAt {
        provider: tisty_core::config::WEBDAV.into(),
        account: "https://ana@cloud.example.com/dav/Tisty/".into(),
        email: "ana@cloud.example.com".into(),
    }));
    let (_, home) = turned_at(&session).unwrap();
    let tree = tisty_carrier::mirrored_at(&home);
    std::fs::create_dir_all(&tree).unwrap();
    let chosen = |sealed: &str| {
        std::fs::write(
            tree.join("tisty.toml"),
            format!("shape = 3\nsealed = \"{sealed}\"\n"),
        )
        .unwrap();
        chosen_cloud(&session, false).map_err(|refusal| refusal.code)
    };

    assert_eq!(chosen("cloud-a"), Ok("cloud-a".to_string()));
    assert_eq!(chosen("cloud-a.1"), Err("sealingTurned"));
}

#[test]
fn a_rekey_that_already_switched_reads_as_wiping_what_is_left() {
    let told = standing_of(&Left {
        on: true,
        turn: Turn::Rekey,
        turned: 1,
        switched: true,
        cloud: "cloud-a".into(),
        named: "key".into(),
        moved: 0,
        closed: true,
        giving_up: false,
    });

    assert_eq!((told.turn, told.step), ("rekey", "wiping"));
}
