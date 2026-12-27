use super::*;
use tisty_core::config::{CloudAt, Sync};

fn seed(byte: u8) -> Seed {
    Seed::from_bytes(&[byte; 32])
}

fn account(name: &str) -> CloudAt {
    CloudAt {
        provider: tisty_core::config::WEBDAV.into(),
        account: format!("https://{name}@cloud.example.com/dav/Tisty/"),
        email: format!("{name}@cloud.example.com"),
    }
}

fn store_name() -> String {
    format!(
        "store_{}",
        ulid::Ulid::generate().to_string().to_lowercase()
    )
}

fn opened(kept: &tempfile::TempDir) -> Mutex<Session> {
    let paths = Paths::new(kept.path().join("data"), kept.path().join("config"));
    let mut session = Session::at(paths).unwrap();
    let here = session.config.device_id.clone();
    session
        .commit(Op::DeviceJoin {
            d: here,
            k: Some(tisty_core::DeviceKind::Machine),
            p: None,
        })
        .unwrap();
    session.config.sync = Some(Sync::Cloud(account("mario")));
    Mutex::new(session)
}

fn on(session: &Mutex<Session>, at: CloudAt) {
    held(session).config.sync = Some(Sync::Cloud(at));
}

fn sealed_up_there(session: &Mutex<Session>, cloud: &str) {
    let session = held(session);
    let at = tisty_carrier::cloud_of(session.config.sync.as_ref())
        .unwrap()
        .clone();
    let tree = tisty_carrier::mirrored_at(&session.reach.home_of(&at));
    std::fs::create_dir_all(&tree).unwrap();
    std::fs::write(
        tree.join("tisty.toml"),
        format!("shape = 3\nneeds = \"1.35.0\"\nsealed = \"{cloud}\"\n"),
    )
    .unwrap();
}

fn said_sealed(session: &Mutex<Session>, cloud: &str, by: &Seed) -> String {
    let named = CloudKey::of(by).named_for(cloud);
    held(session)
        .commit(Op::CloudSealed {
            s: cloud.to_string(),
            k: Some(named.clone()),
        })
        .unwrap();
    named
}

fn sealed_now(session: &Mutex<Session>) -> Option<Locked> {
    held(session).reach.keyed().map(|one| one.locked)
}

#[test]
fn a_sealed_cloud_is_keyed_when_this_machine_holds_its_phrase() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    keep(&held(&session).paths, &seed(7)).unwrap();
    let named = said_sealed(&session, "cloud_one", &seed(7));
    sealed_up_there(&session, "cloud_one");

    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(
        sealed_now(&session),
        Some(Locked {
            at: account("mario"),
            cloud: "cloud_one".into(),
            named,
        })
    );
    assert!(held(&session).reach.tried().is_none());
}

#[test]
fn without_the_phrase_the_cloud_is_read_as_it_stands_and_the_try_is_remembered() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    said_sealed(&session, "cloud_one", &seed(7));
    sealed_up_there(&session, "cloud_one");

    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(sealed_now(&session), None);
    let tried = held(&session).reach.tried().unwrap();
    assert_eq!(tried.locked.cloud, "cloud_one");
}

#[test]
fn another_account_is_worked_out_again_rather_than_read_with_the_last_one_key() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    keep(&held(&session).paths, &seed(7)).unwrap();
    said_sealed(&session, "cloud_one", &seed(7));
    sealed_up_there(&session, "cloud_one");
    tauri::async_runtime::block_on(seal_the_cloud(&session));

    on(&session, account("otra"));
    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(
        sealed_now(&session).map(|one| one.at),
        Some(account("otra"))
    );
}

#[test]
fn a_cloud_the_log_no_longer_names_sealed_is_read_plain_again() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    keep(&held(&session).paths, &seed(7)).unwrap();
    said_sealed(&session, "cloud_one", &seed(7));
    sealed_up_there(&session, "cloud_one");
    tauri::async_runtime::block_on(seal_the_cloud(&session));

    held(&session)
        .commit(Op::CloudSealed {
            s: "cloud_one".into(),
            k: None,
        })
        .unwrap();
    let tree = {
        let session = held(&session);
        tisty_carrier::mirrored_at(&session.reach.home_of(&account("mario")))
    };
    std::fs::remove_file(tree.join("tisty.toml")).unwrap();
    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(sealed_now(&session), None);
}

#[test]
fn a_seed_kept_under_a_store_this_one_took_in_is_brought_under_its_name() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    let paths = held(&session).paths.clone();
    let old = store_name();
    keep_at(&format!("identity-{old}"), &seed(7)).unwrap();

    let found = kept_seed(&paths, &old, &|_| true);

    assert_eq!(*found.unwrap().to_bytes(), *seed(7).to_bytes());
    assert_eq!(
        *kept_at(&scope(&paths).unwrap())
            .unwrap()
            .unwrap()
            .to_bytes(),
        *seed(7).to_bytes()
    );
}

#[test]
fn a_seed_under_a_store_taken_in_that_does_not_fit_is_left_where_it_is() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    let paths = held(&session).paths.clone();
    let old = store_name();
    keep_at(&format!("identity-{old}"), &seed(8)).unwrap();

    assert!(kept_seed(&paths, &old, &|_| false).is_none());
    assert!(kept_at(&scope(&paths).unwrap()).unwrap().is_none());
}

#[test]
fn this_store_own_seed_comes_first_when_it_fits() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    let paths = held(&session).paths.clone();
    keep(&paths, &seed(7)).unwrap();
    let old = store_name();
    keep_at(&format!("identity-{old}"), &seed(8)).unwrap();

    let found = kept_seed(&paths, &old, &|_| true);

    assert_eq!(*found.unwrap().to_bytes(), *seed(7).to_bytes());
}

fn kept_seed(paths: &Paths, forebear: &str, fits: &dyn Fn(&Seed) -> bool) -> Option<Seed> {
    let forebears = BTreeSet::from([forebear.to_string()]);
    kept(paths, &forebears, fits).unwrap()
}

#[test]
fn a_new_address_on_the_same_account_is_the_same_sealed_cloud() {
    let locked = |email: &str| Locked {
        at: CloudAt {
            email: email.into(),
            ..account("mario")
        },
        cloud: "cloud_one".into(),
        named: "key_a".into(),
    };

    assert_eq!(
        locked("mario@cloud.example.com"),
        locked("otro@cloud.example.com")
    );
    assert_ne!(
        locked("mario@cloud.example.com"),
        Locked {
            at: account("otra"),
            ..locked("mario@cloud.example.com")
        }
    );
}

#[test]
fn the_keychain_is_never_read_before_an_identity_exists() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    keep(&held(&session).paths, &seed(7)).unwrap();
    let asked = scope(&held(&session).paths).unwrap();
    let before = crate::reaching::reads_of(&asked);

    assert!(seed_here(&session).unwrap().is_none());
    assert!(seed_person(&session).unwrap().is_none());

    assert_eq!(crate::reaching::reads_of(&asked), before);
}

#[test]
fn once_an_identity_exists_its_seed_is_read_once_until_it_is_begun_or_typed_again() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    keep(&held(&session).paths, &seed(7)).unwrap();
    begun(&mut held(&session), &seed(7)).unwrap();
    let asked = scope(&held(&session).paths).unwrap();
    let before = crate::reaching::reads_of(&asked);

    let first = seed_person(&session).unwrap();
    let again = seed_person(&session).unwrap();

    assert_eq!(first, Some(seed(7).root().person()));
    assert_eq!(again, first);
    assert_eq!(crate::reaching::reads_of(&asked) - before, 1);
    held(&session).reach.seed_dropped();
    seed_person(&session).unwrap();
    assert_eq!(crate::reaching::reads_of(&asked) - before, 2);
}

#[test]
fn a_machine_that_never_read_the_event_keys_the_cloud_with_its_own_phrase() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    keep(&held(&session).paths, &seed(7)).unwrap();
    begun(&mut held(&session), &seed(7)).unwrap();
    sealed_up_there(&session, "cloud_one");

    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(
        sealed_now(&session).map(|one| one.named),
        Some(CloudKey::of(&seed(7)).named_for("cloud_one"))
    );
}

#[test]
fn without_an_identity_a_sealed_cloud_never_asks_the_keychain_for_a_phrase() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    keep(&held(&session).paths, &seed(7)).unwrap();
    sealed_up_there(&session, "cloud_one");
    let asked = scope(&held(&session).paths).unwrap();
    let before = crate::reaching::reads_of(&asked);

    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(sealed_now(&session), None);
    assert_eq!(crate::reaching::reads_of(&asked), before);
}

fn word_here(session: &Mutex<Session>, word: &str) {
    let tree = {
        let session = held(session);
        tisty_carrier::mirrored_at(&session.reach.home_of(&account("mario")))
    };
    std::fs::create_dir_all(&tree).unwrap();
    std::fs::write(tree.join("tisty.toml"), word).unwrap();
}

#[test]
fn a_place_that_says_plain_while_the_log_names_it_sealed_is_still_read_sealed() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    keep(&held(&session).paths, &seed(7)).unwrap();
    said_sealed(&session, "cloud_one", &seed(7));
    word_here(&session, "shape = 3\n");

    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(
        sealed_now(&session).map(|one| one.cloud),
        Some("cloud_one".into())
    );
}

#[test]
fn a_cloud_still_being_sealed_is_read_plain_even_once_the_log_names_its_key() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    keep(&held(&session).paths, &seed(7)).unwrap();
    said_sealed(&session, "cloud_one", &seed(7));
    word_here(&session, "shape = 3\nsealing = \"copying:seal:dev_a:1\"\n");

    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(sealed_now(&session), None);
}

#[test]
fn the_machine_sealing_the_cloud_reads_it_plain_while_its_journal_stands() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    keep(&held(&session).paths, &seed(7)).unwrap();
    said_sealed(&session, "cloud_one", &seed(7));
    word_here(&session, "shape = 3\n");
    let home = held(&session).reach.home_of(&account("mario"));
    std::fs::write(
        home.join("sealing.json"),
        r#"{"v":1,"cloud":"cloud_one","named":"x","device":"dev_a","nonce":"1","on":true,"phase":"claimed","moved":0}"#,
    )
    .unwrap();

    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(sealed_now(&session), None);
}

fn store_of(session: &Mutex<Session>) -> String {
    tisty_core::store::peek_identity(held(session).paths.store()).unwrap()
}

#[test]
fn a_key_another_machine_handed_here_opens_a_sealed_cloud_without_the_phrase() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    let cloud = store_of(&session);
    let key = CloudKey::of(&seed(7));
    crate::handed::keep(&cloud, &key).unwrap();
    held(&session).config.key_handed = Some(cloud.clone());
    sealed_up_there(&session, &cloud);

    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(
        sealed_now(&session).map(|one| one.named),
        Some(key.named_for(&cloud))
    );
    assert_eq!(
        cloud_key(&session, &tisty_carrier::SealedAs::of(cloud.as_str(), 0))
            .unwrap()
            .map(|one| one.named_for(&cloud)),
        Some(key.named_for(&cloud))
    );
}

#[test]
fn a_key_kept_but_never_said_handed_is_not_read() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    let cloud = store_of(&session);
    crate::handed::keep(&cloud, &CloudKey::of(&seed(7))).unwrap();
    sealed_up_there(&session, &cloud);

    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(sealed_now(&session), None);
    assert!(
        cloud_key(&session, &tisty_carrier::SealedAs::of(cloud.as_str(), 0))
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_key_handed_for_another_cloud_never_opens_this_one() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    let cloud = store_of(&session);
    let key = CloudKey::of(&seed(7));
    let other = format!("{cloud}_other");
    crate::handed::keep(&other, &key).unwrap();
    held(&session).config.key_handed = Some(other);
    sealed_up_there(&session, &cloud);

    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(sealed_now(&session), None);
}

#[test]
fn a_key_handed_here_wins_over_a_phrase_only_guessed_for_the_cloud() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    let cloud = store_of(&session);
    keep(&held(&session).paths, &seed(3)).unwrap();
    begun(&mut held(&session), &seed(3)).unwrap();
    let key = CloudKey::of(&seed(7));
    crate::handed::keep(&cloud, &key).unwrap();
    held(&session).config.key_handed = Some(cloud.clone());
    sealed_up_there(&session, &cloud);

    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(
        sealed_now(&session).map(|one| one.named),
        Some(key.named_for(&cloud))
    );
}

#[test]
fn a_handed_key_gone_from_the_keychain_falls_back_to_the_phrase() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    let cloud = store_of(&session);
    keep(&held(&session).paths, &seed(7)).unwrap();
    begun(&mut held(&session), &seed(7)).unwrap();
    held(&session).config.key_handed = Some(cloud.clone());

    assert_eq!(
        cloud_key(&session, &tisty_carrier::SealedAs::of(cloud.as_str(), 0))
            .unwrap()
            .map(|one| one.named_for(&cloud)),
        Some(CloudKey::of(&seed(7)).named_for(&cloud))
    );
}

#[test]
fn a_place_said_plain_while_the_log_names_it_sealed_is_never_synced_by_a_machine_without_the_key() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    said_sealed(&session, "cloud_one", &seed(7));
    word_here(&session, "shape = 3\n");

    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(sealed_now(&session), None);
    assert_eq!(
        held(&session).carrying().err().map(|refusal| refusal.code),
        Some("cloudSealed")
    );
}

#[test]
fn a_place_the_log_never_named_sealed_is_still_carried_plain() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    word_here(&session, "shape = 3\n");

    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_ne!(
        held(&session).carrying().err().map(|refusal| refusal.code),
        Some("cloudSealed")
    );
}

#[test]
fn leaving_the_cloud_for_another_way_of_syncing_lets_its_rounds_go_again() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    said_sealed(&session, "cloud_one", &seed(7));
    word_here(&session, "shape = 3\n");
    tauri::async_runtime::block_on(seal_the_cloud(&session));
    assert!(held(&session).reach.tried().is_some());

    held(&session).config.sync = None;
    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert!(held(&session).reach.tried().is_none());
    assert_ne!(
        held(&session).carrying().err().map(|refusal| refusal.code),
        Some("cloudSealed")
    );
}

#[test]
fn an_identity_begun_before_any_round_signs_at_once() {
    let kept = tempfile::tempdir().unwrap();
    let paths = Paths::new(kept.path().join("data"), kept.path().join("config"));
    let session = Mutex::new(Session::at(paths).unwrap());
    keep(&held(&session).paths, &seed(7)).unwrap();

    begun(&mut held(&session), &seed(7)).unwrap();

    let session = held(&session);
    let here = session.config.device_id.clone();
    assert!(session.state.devices.contains(&here));
    assert!(tisty_sharing::signer(&session.paths, &session.state, &here).is_some());
}

#[test]
fn the_phrase_standing_reads_the_log_and_never_the_keychain() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    assert_eq!(phrase_standing(&held(&session)), "none");

    keep(&held(&session).paths, &seed(7)).unwrap();
    begun(&mut held(&session), &seed(7)).unwrap();
    let asked = scope(&held(&session).paths).unwrap();
    let before = crate::reaching::reads_of(&asked);
    assert_eq!(phrase_standing(&held(&session)), "loose");

    held(&session).config.phrase_confirmed = Some(seed(7).root().person().fingerprint());
    assert_eq!(phrase_standing(&held(&session)), "ok");
    assert_eq!(crate::reaching::reads_of(&asked), before);
}

#[test]
fn a_phrase_named_in_the_log_for_other_computers_stands_elsewhere() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    keep(&held(&session).paths, &seed(7)).unwrap();
    begun(&mut held(&session), &seed(7)).unwrap();
    let mut session = held(&session);
    session.config.device_id = tisty_core::DeviceId("dev_another0".into());

    assert_eq!(phrase_standing(&session), "elsewhere");
}

fn confirmed_without_its_seed(session: &Mutex<Session>) {
    begun(&mut held(session), &seed(7)).unwrap();
    held(session).config.phrase_confirmed = Some(seed(7).root().person().fingerprint());
}

#[test]
fn a_confirmed_phrase_this_machine_no_longer_keeps_stands_elsewhere() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    confirmed_without_its_seed(&session);

    assert_eq!(phrase_looked(&session), "elsewhere");
}

#[test]
fn the_phrase_standing_reads_the_seed_once_and_only_where_the_log_names_this_machine() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    let asked = scope(&held(&session).paths).unwrap();
    let before = crate::reaching::reads_of(&asked);
    assert_eq!(phrase_looked(&session), "none");
    assert_eq!(crate::reaching::reads_of(&asked), before);

    keep(&held(&session).paths, &seed(7)).unwrap();
    confirmed_without_its_seed(&session);
    assert_eq!(phrase_looked(&session), "ok");
    assert_eq!(phrase_looked(&session), "ok");
    assert_eq!(crate::reaching::reads_of(&asked) - before, 1);

    held(&session).reach.seed_dropped();
    held(&session).config.device_id = DeviceId("dev_another0".into());
    assert_eq!(phrase_looked(&session), "elsewhere");
    assert_eq!(crate::reaching::reads_of(&asked) - before, 1);
}

#[test]
fn a_phrase_typed_again_after_reinstalling_stands_confirmed() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    confirmed_without_its_seed(&session);
    phrase_looked(&session);

    keep(&held(&session).paths, &seed(7)).unwrap();
    held(&session).reach.seed_dropped();

    assert_eq!(phrase_looked(&session), "ok");
}

#[test]
fn a_seed_that_could_not_be_read_leaves_the_phrase_confirmed() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    confirmed_without_its_seed(&session);
    crate::reaching::unreadable(&scope(&held(&session).paths).unwrap());

    assert_eq!(phrase_looked(&session), "ok");
}

#[test]
fn a_machine_that_signs_without_ever_keeping_the_phrase_is_not_asked_to_confirm_it() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    begun(&mut held(&session), &seed(7)).unwrap();

    assert_eq!(phrase_looked(&session), "elsewhere");
}

#[test]
fn a_read_begun_before_the_phrase_was_typed_never_hides_it() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    confirmed_without_its_seed(&session);

    let late = seed_person_by(&session, || {
        let found = seed_here(&session)?.map(|seed| seed.root().person());
        keep(&held(&session).paths, &seed(7))?;
        held(&session).reach.seed_dropped();
        Ok(found)
    });

    assert_eq!(late.unwrap(), None);
    assert_eq!(phrase_standing(&held(&session)), "ok");
    assert_eq!(
        seed_person(&session).unwrap(),
        Some(seed(7).root().person())
    );
}

// The provider shows the place as it was before the key turned: the first word, and nothing kept here says otherwise.
const BEFORE_THE_TURN: &str = "shape = 3\nneeds = \"1.35.0\"\nsealed = \"cloud_one\"\n";

#[test]
fn a_log_that_names_the_turned_key_never_lets_the_phrase_s_first_key_read_the_old_place() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    keep(&held(&session).paths, &seed(7)).unwrap();
    begun(&mut held(&session), &seed(7)).unwrap();
    held(&session)
        .commit(Op::CloudSealed {
            s: "cloud_one".into(),
            k: Some(CloudKey::of_turn(&seed(7), 1).named_for("cloud_one")),
        })
        .unwrap();
    word_here(&session, BEFORE_THE_TURN);

    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(sealed_now(&session), None);
    assert_eq!(
        held(&session).carrying().err().map(|refusal| refusal.code),
        Some("cloudSealed")
    );
}

#[test]
fn a_known_limit_with_no_log_heard_the_phrase_keys_the_place_as_it_was_before_the_turn() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    keep(&held(&session).paths, &seed(7)).unwrap();
    begun(&mut held(&session), &seed(7)).unwrap();
    word_here(&session, BEFORE_THE_TURN);

    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(
        sealed_now(&session).map(|one| one.named),
        Some(CloudKey::of(&seed(7)).named_for("cloud_one"))
    );
}

fn turned_word(cloud: &str) -> String {
    format!("shape = 3\nneeds = \"1.35.0\"\nsealed = \"{cloud}.1\"\nsealing = \"rekey:resting\"\n")
}

fn turned_key(by: u8, turned: u32) -> CloudKey {
    CloudKey::of_turn(&seed(by), turned)
}

fn keyed_turn(session: &Mutex<Session>) -> Option<u32> {
    held(session).reach.keyed().map(|one| one.key.turned())
}

fn logged(session: &Mutex<Session>, cloud: &str, named: &str) {
    held(session)
        .commit(Op::CloudSealed {
            s: cloud.to_string(),
            k: Some(named.to_string()),
        })
        .unwrap();
}

fn handed_here(session: &Mutex<Session>, cloud: &str, key: &CloudKey) {
    crate::handed::keep(cloud, key).unwrap();
    held(session).config.key_handed = Some(cloud.to_string());
}

fn home_here(session: &Mutex<Session>) -> PathBuf {
    held(session).reach.home_of(&account("mario"))
}

#[test]
fn a_machine_with_the_phrase_whose_log_names_the_turned_key_is_keyed_with_it() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    keep(&held(&session).paths, &seed(7)).unwrap();
    let named = turned_key(7, 1).named_for("cloud_one");
    logged(&session, "cloud_one", &named);
    word_here(&session, &turned_word("cloud_one"));

    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(keyed_turn(&session), Some(1));
    assert_eq!(sealed_now(&session).map(|one| one.named), Some(named));
}

#[test]
fn an_open_computer_lets_go_of_the_first_key_as_soon_as_the_word_says_the_cloud_went_on() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    keep(&held(&session).paths, &seed(7)).unwrap();
    said_sealed(&session, "cloud_one", &seed(7));
    sealed_up_there(&session, "cloud_one");
    tauri::async_runtime::block_on(seal_the_cloud(&session));
    assert_eq!(keyed_turn(&session), Some(0));

    word_here(&session, &turned_word("cloud_one"));
    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(keyed_turn(&session), None);
    assert_eq!(
        held(&session).carrying().err().map(|refusal| refusal.code),
        Some("cloudSealed")
    );
    assert_eq!(
        held(&session).reach.tried().map(|tried| tried.settled),
        Some(false)
    );
}

#[test]
fn a_computer_holding_only_a_handed_first_key_drops_it_once_the_word_says_the_cloud_went_on() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    let cloud = store_of(&session);
    handed_here(&session, &cloud, &turned_key(7, 0));
    sealed_up_there(&session, &cloud);
    tauri::async_runtime::block_on(seal_the_cloud(&session));
    assert_eq!(keyed_turn(&session), Some(0));

    word_here(&session, &turned_word(&cloud));
    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(keyed_turn(&session), None);
    assert_eq!(
        held(&session).carrying().err().map(|refusal| refusal.code),
        Some("cloudSealed")
    );
}

#[test]
fn a_handed_key_opens_the_cloud_only_where_it_is_the_logged_one_or_comes_after() {
    for (named_there, handed, opens) in [(0, 1, true), (1, 1, true), (2, 1, false)] {
        let kept = tempfile::tempdir().unwrap();
        let session = opened(&kept);
        let cloud = store_of(&session);
        logged(
            &session,
            &cloud,
            &turned_key(7, named_there).named_for(&cloud),
        );
        handed_here(&session, &cloud, &turned_key(7, handed));
        word_here(&session, &turned_word(&cloud));

        tauri::async_runtime::block_on(seal_the_cloud(&session));

        assert_eq!(
            keyed_turn(&session),
            opens.then_some(handed),
            "the log names {named_there}"
        );
    }
}

#[test]
fn a_word_gone_back_to_the_first_key_never_takes_a_machine_back_once_it_used_the_next() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    keep(&held(&session).paths, &seed(7)).unwrap();
    begun(&mut held(&session), &seed(7)).unwrap();
    word_here(&session, BEFORE_THE_TURN);
    tisty_carrier::key_used(
        &home_here(&session),
        &tisty_carrier::SealedAs::of("cloud_one", 1),
    )
    .unwrap();

    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(keyed_turn(&session), Some(1));
}

#[test]
fn a_phrase_is_told_apart_as_later_earlier_fitting_or_another_person_s() {
    let locked = Locked {
        at: account("mario"),
        cloud: "cloud_one".into(),
        named: turned_key(7, 1).named_for("cloud_one"),
    };
    let told = |by: u8, turned: Option<u32>| match picked(&seed(by), &locked, turned) {
        Picked::Fits(key) => ("fits", Some(key.turned())),
        Picked::Later(key) => ("later", Some(key.turned())),
        Picked::Nothing => ("nothing", None),
    };

    assert_eq!(told(7, Some(2)), ("later", Some(2)));
    assert_eq!(told(7, Some(0)), ("nothing", None));
    assert_eq!(told(7, Some(1)), ("fits", Some(1)));
    assert_eq!(told(7, None), ("fits", Some(1)));
    assert_eq!(told(4, Some(1)), ("nothing", None));
}

#[test]
fn the_key_asked_by_turn_or_by_name_is_that_one_and_never_a_handed_key_of_another() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    let cloud = store_of(&session);
    let handed = turned_key(7, 0);
    handed_here(&session, &cloud, &handed);
    let at_turn = |turned: u32| {
        cloud_key(
            &session,
            &tisty_carrier::SealedAs::of(cloud.as_str(), turned),
        )
        .unwrap()
        .map(|key| key.named_for(&cloud))
    };
    let by_name = |named: &str| {
        key_named(&session, &cloud, named)
            .unwrap()
            .map(|key| key.named_for(&cloud))
    };
    assert_eq!(at_turn(1), None);
    assert_eq!(by_name(&turned_key(3, 1).named_for(&cloud)), None);

    keep(&held(&session).paths, &seed(3)).unwrap();
    begun(&mut held(&session), &seed(3)).unwrap();

    assert_eq!(at_turn(0), Some(handed.named_for(&cloud)));
    assert_eq!(at_turn(1), Some(turned_key(3, 1).named_for(&cloud)));
    for key in [handed, turned_key(3, 0), turned_key(3, 1)] {
        let named = key.named_for(&cloud);
        assert_eq!(by_name(&named), Some(named.clone()));
    }
    assert_eq!(by_name("no key"), None);
}

#[test]
fn the_log_keeps_the_name_of_a_key_whole_however_late_its_turn() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    let named = turned_key(7, tisty_share_proto::cloud::MOST_TURNS).named_for("cloud_one");

    logged(&session, "cloud_one", &named);

    assert_eq!(held(&session).state.sealed.get("cloud_one"), Some(&named));
}

#[test]
fn a_cloud_that_still_shows_the_word_from_before_is_asked_again_at_the_next_round() {
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    let cloud = store_name();
    keep(&held(&session).paths, &seed(7)).unwrap();
    logged(&session, &cloud, &turned_key(7, 0).named_for(&cloud));
    word_here(&session, &turned_word(&cloud));
    let plain: std::sync::Arc<dyn tisty_carrier::Remote> =
        std::sync::Arc::new(crate::handed::tests::Shelf::default());
    crate::reaching::stands_in(&home_here(&session), plain.clone());
    let next = turned_key(7, 1);
    let named = next.named_for(&cloud);
    tisty_carrier::Sealed::opened(plain.clone(), next, &cloud, &named)
        .unwrap()
        .mark_it()
        .unwrap();
    let shows = |word: String| {
        let at = kept.path().join("word");
        std::fs::write(&at, word).unwrap();
        plain
            .put(tisty_carrier::NAMED, &at, tisty_carrier::Expect::Any)
            .unwrap();
        tauri::async_runtime::block_on(seal_the_cloud(&session));
        keyed_turn(&session)
    };
    let closing = format!("shape = 3\nsealed = \"{cloud}\"\nsealing = \"rekey:closed:dev_a:1\"\n");

    assert_eq!(shows(closing), None);
    assert_eq!(shows(turned_word(&cloud)), Some(1));

    assert_eq!(held(&session).state.sealed.get(&cloud), Some(&named));
}

#[test]
fn a_cloud_whose_word_went_missing_is_still_read_with_the_key_handed_here_before_any_log_names_it()
{
    let kept = tempfile::tempdir().unwrap();
    let session = opened(&kept);
    let cloud = store_of(&session);
    handed_here(&session, &cloud, &turned_key(7, 0));
    assert_eq!(held(&session).state.sealed_cloud(), None);
    word_here(&session, "shape = 3\nneeds = \"1.34.0\"\n");

    tauri::async_runtime::block_on(seal_the_cloud(&session));

    assert_eq!(keyed_turn(&session), Some(0));
}
