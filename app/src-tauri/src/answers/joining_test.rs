use tisty_core::event::{DocAdd, FolderAdd, Said, TaskAdd};
use tisty_core::untouched::SOWN_BY;
use tisty_core::{DeviceId, Op, Paths, Store};

use super::super::carried_cloud::{Dav, forgotten};
use super::*;

fn guide_folder(id: ulid::Ulid) -> Op {
    Op::FolderAdd {
        id,
        d: FolderAdd {
            name: tisty_core::untouched::guide_folders()[1].into(),
            order: "a0".into(),
            parent: None,
            icon: None,
            color: None,
            computer: None,
        },
    }
}

fn opened_once() -> (tempfile::TempDir, Paths, Store) {
    let room = tempfile::tempdir().unwrap();
    let paths = Paths::new(room.path().join("data"), room.path().join("config"));
    let who = DeviceId("mac_a".into());
    let mut store = Store::open(paths.store(), who.clone()).unwrap();
    store.append_batch(tisty_core::model::sown("es")).unwrap();
    let folder = ulid::Ulid::generate();
    store.append(guide_folder(folder)).unwrap();
    let body = "# Guía\n\nAsí se usa.\n";
    let made = tisty_core::docs::create(&paths.docs(), &who, body).unwrap();
    store
        .append(Op::DocAdd {
            id: ulid::Ulid::generate(),
            d: DocAdd {
                file: made.id,
                order: "a0".into(),
                by: Some(SOWN_BY.into()),
                guest: true,
                said: Some(Said::of(body)),
                folder: Some(folder),
                ..DocAdd::default()
            },
        })
        .unwrap();
    (room, paths, store)
}

#[test]
fn only_a_place_holding_another_history_opens_the_doors() {
    assert!(apart("wouldReset"));
    assert!(apart("otherStore"));
    assert!(!apart("restoredApart"));
    assert!(!apart("syncFailed"));
}

#[test]
fn a_machine_that_only_opened_once_joins_without_asking_and_keeps_a_backup() {
    let (_room, paths, store) = opened_once();
    drop(store);

    let backup = quietly_joined(&paths, false).expect("a new machine was asked anyway");

    assert!(backup.is_file());
    assert!(backup.starts_with(paths.private()));
    assert!(!tisty_core::store::inhabited(paths.store()));
}

#[test]
fn a_machine_with_a_single_task_of_the_persons_is_left_exactly_as_it_was() {
    let (_room, paths, mut store) = opened_once();
    store
        .append(Op::TaskAdd {
            id: ulid::Ulid::generate(),
            d: TaskAdd::new("Pagar la luz", "a0"),
        })
        .unwrap();
    drop(store);
    let before = tisty_core::store::read_all(paths.store()).unwrap().len();

    assert!(quietly_joined(&paths, false).is_none());
    assert_eq!(
        tisty_core::store::read_all(paths.store()).unwrap().len(),
        before
    );
    assert!(!paths.private().join("before-joining").exists());
}

#[test]
fn a_place_that_names_no_history_is_never_taken_without_asking() {
    let kin = tisty_carrier::Kin::Strangers;

    assert!(!may_adopt("wouldReset", Some("01THEIRS"), &kin, None));
    assert!(!may_adopt("otherStore", None, &kin, None));
    assert!(!may_adopt("otherStore", Some("  "), &kin, None));
}

#[test]
fn a_new_machine_takes_a_named_history_it_has_never_taken() {
    assert!(may_adopt(
        "otherStore",
        Some("01THEIRS"),
        &tisty_carrier::Kin::Strangers,
        None
    ));
    assert!(may_adopt(
        "otherStore",
        Some("01THEIRS"),
        &tisty_carrier::Kin::SameLineage,
        Some("01EARLIER")
    ));
}

#[test]
fn a_history_whose_names_clash_cannot_be_read_or_is_another_person_s_still_opens_the_doors() {
    for kin in [
        tisty_carrier::Kin::Clash("mac_a".into()),
        tisty_carrier::Kin::Unsure("mac_a".into()),
        tisty_carrier::Kin::OtherPerson("01ROOT".into()),
    ] {
        assert!(!may_adopt("otherStore", Some("01THEIRS"), &kin, None));
    }
}

#[test]
fn the_same_history_is_never_taken_twice_without_asking() {
    assert!(!may_adopt(
        "otherStore",
        Some("01THEIRS"),
        &tisty_carrier::Kin::Strangers,
        Some("01THEIRS\n")
    ));
}

fn on_a_cloud(paths: &Paths, sown: bool) {
    let mut config = tisty_core::Config::load_or_init(paths).unwrap();
    config.sown = Some(sown);
    config.sync = Some(tisty_core::config::Sync::Cloud(
        tisty_core::config::CloudAt {
            provider: tisty_core::config::WEBDAV.into(),
            account: "https://mario@cloud.example.com/dav/Tisty/".into(),
            email: "mario@cloud.example.com".into(),
        },
    ));
    config.save(paths).unwrap();
}

#[test]
fn a_new_machine_that_took_a_clouds_history_opens_with_nothing_of_its_own() {
    for sown in [false, true] {
        let (_room, paths, store) = opened_once();
        drop(store);
        on_a_cloud(&paths, sown);

        quietly_joined(&paths, false).expect("a new machine was asked anyway");
        let session = Session::at(paths.clone()).unwrap();

        assert!(session.state.lists.is_empty(), "sown was {sown}");
        assert!(
            !tisty_core::store::inhabited(paths.store()),
            "with something of its own the place's history is another's, and it asks: sown was {sown}"
        );
    }
}

fn round(session: &Session) -> Result<tisty_carrier::Moved, Refusal> {
    session
        .carrying()?
        .carry(
            &session.here(),
            tisty_carrier::Round {
                way: tisty_carrier::Way::Both,
                alive: &[],
                holds: session.config.holds(),
                saying: &mut |_| {},
            },
        )
        .map_err(said)
}

fn on_the_dav(dav: &Dav, home: &std::path::Path) -> Session {
    let mut session = Session::at(Paths::new(home.join("data"), home.join("config"))).unwrap();
    session
        .keep(|c| c.sync = Some(tisty_core::config::Sync::cloud(dav.at.clone())))
        .unwrap();
    session
}

#[test]
fn a_new_machine_ends_with_the_clouds_history_and_is_never_told_of_another() {
    let dav = Dav::serving();
    let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut one = on_the_dav(&dav, first.path());
    one.take_a_seat().unwrap();
    one.commit(Op::TaskAdd {
        id: ulid::Ulid::generate(),
        d: TaskAdd::new("Pagar la luz", "a0"),
    })
    .unwrap();
    round(&one).unwrap();

    let mut two = on_the_dav(&dav, second.path());
    two.commit(guide_folder(ulid::Ulid::generate())).unwrap();
    assert_eq!(two.config.sown, Some(false));
    let refused = round(&two).expect_err("a machine with a folder of its own was not told apart");
    let kin = two.carrying().unwrap().kin(&two.here());
    assert!(new_here(&two.paths));
    assert!(may_adopt(refused.code, refused.name.as_deref(), &kin, None));
    two.keep(|c| c.took_quietly = refused.name.clone()).unwrap();
    quietly_joined(&two.paths, letting_in(&two)).expect("a new machine was asked anyway");
    let paths = two.paths.clone();
    drop(two);

    let mut two = Session::at(paths).unwrap();
    let joined = round(&two).map(|_| ());

    assert_eq!(joined.map_err(|why| why.code), Ok(()));
    two.reload().unwrap();
    let titles: Vec<_> = two.state.tasks.values().map(|one| &one.title).collect();
    assert_eq!(titles, ["Pagar la luz"]);
    assert!(two.state.lists.is_empty());
    forgotten(&dav.at);
}

#[test]
fn a_machine_that_chose_to_join_a_cloud_before_its_lists_were_sown_opens_with_nothing_of_its_own() {
    let (room, paths, mut store) = opened_once();
    store
        .append(Op::TaskAdd {
            id: ulid::Ulid::generate(),
            d: TaskAdd::new("Pagar la luz", "a0"),
        })
        .unwrap();
    drop(store);
    on_a_cloud(&paths, false);

    let backup = room.path().join("before.zip");
    backup::reset_as(&paths, &backup, paths.cache(), None, false).unwrap();
    Session::at(paths.clone()).unwrap();

    assert!(backup.is_file());
    assert!(!tisty_core::store::inhabited(paths.store()));
}

#[test]
fn a_machine_with_a_task_of_the_persons_is_not_joined_to_a_cloud_without_asking() {
    let (_room, paths, mut store) = opened_once();
    store
        .append(Op::TaskAdd {
            id: ulid::Ulid::generate(),
            d: TaskAdd::new("Pagar la luz", "a0"),
        })
        .unwrap();
    drop(store);
    on_a_cloud(&paths, false);
    let was = tisty_core::Config::load_or_init(&paths).unwrap();

    assert!(quietly_joined(&paths, false).is_none());

    let now = tisty_core::Config::load_or_init(&paths).unwrap();
    assert_eq!((now.device_id, now.sown), (was.device_id, was.sown));
    let session = Session::at(paths).unwrap();
    assert!(
        session
            .state
            .tasks
            .values()
            .any(|one| one.title == "Pagar la luz")
    );
}

#[test]
fn a_machine_already_set_aside_is_not_set_aside_again() {
    let (_room, paths, store) = opened_once();
    drop(store);
    quietly_joined(&paths, false).expect("a new machine was asked anyway");

    assert!(quietly_joined(&paths, false).is_none());
    let kept = std::fs::read_dir(paths.private().join("before-joining"))
        .unwrap()
        .count();
    assert_eq!(kept, 1);
}

#[test]
fn a_machine_let_into_the_encrypted_cloud_joins_quietly_with_the_key_it_was_let_in_by() {
    let (_room, paths, store) = opened_once();
    drop(store);
    let was = tisty_core::Config::load_or_init(&paths).unwrap().device_id;
    let key = tisty_core::signing::mine(&paths, &was).map(|one| tisty_core::signing::shown(&one));

    quietly_joined(&paths, true).expect("a new machine was asked anyway");

    assert!(!tisty_core::store::inhabited(paths.store()));
    let now = tisty_core::Config::load_or_init(&paths).unwrap().device_id;
    assert_ne!(now, was);
    assert_eq!(tisty_core::signing::shown_kept(&paths, &now), key);
}

#[test]
fn only_the_key_handed_for_the_encrypted_cloud_it_syncs_with_lets_a_machine_in() {
    let room = tempfile::tempdir().unwrap();
    let paths = Paths::new(room.path().join("data"), room.path().join("config"));
    let mut session = Session::at(paths).unwrap();
    let at = tisty_core::config::CloudAt {
        provider: tisty_core::config::WEBDAV.into(),
        account: "https://mario@cloud.example.com/dav/Tisty/".into(),
        email: "mario@cloud.example.com".into(),
    };
    session.config.key_handed = Some("store_cloud".into());
    assert!(!letting_in(&session), "a machine on no cloud was let in");

    session.config.sync = Some(tisty_core::config::Sync::Cloud(at.clone()));
    let tree = tisty_carrier::mirrored_at(&session.reach.home_of(&at));
    std::fs::create_dir_all(&tree).unwrap();
    std::fs::write(tree.join(tisty_carrier::NAMED), "shape = 3\n").unwrap();
    assert!(!letting_in(&session), "a plain cloud let a machine in");

    tisty_carrier::seal_word(&tree, &tisty_carrier::SealedAs::of("store_cloud", 0)).unwrap();
    assert!(letting_in(&session));

    let mine = tree
        .join(tisty_carrier::STORE)
        .join(&session.config.device_id.0);
    std::fs::create_dir_all(&mine).unwrap();
    assert!(
        !letting_in(&session),
        "a name that already wrote in the cloud was let in again"
    );
    std::fs::remove_dir_all(&mine).unwrap();

    session.config.key_handed = None;
    assert!(!letting_in(&session), "a machine nobody let in was let in");
}

#[test]
fn a_look_at_the_place_tells_a_store_already_there_from_an_empty_place() {
    let room = tempfile::tempdir().unwrap();
    let place = room.path().join("place");
    let mine = room.path().join("mine").join("store");
    let folder = tisty_carrier::considering(&place);

    assert_eq!(
        peeked(&*folder, &mine, true),
        Peeked {
            fresh: true,
            holds: Some(false)
        }
    );

    Store::open(place.join(tisty_carrier::STORE), DeviceId("win_b".into()))
        .unwrap()
        .append(Op::TaskAdd {
            id: ulid::Ulid::generate(),
            d: TaskAdd::new("Lo de otro equipo", "a0"),
        })
        .unwrap();

    assert_eq!(
        peeked(&*folder, &mine, true),
        Peeked {
            fresh: true,
            holds: Some(true)
        }
    );
}
