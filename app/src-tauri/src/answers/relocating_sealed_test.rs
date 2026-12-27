use base64::Engine;
use tisty_carrier::{Consumer, Round, Shift, Syncing, Way};
use tisty_core::Op;
use tisty_core::config::Holds;
use tisty_share_proto::cloud::CloudKey;
use tisty_share_proto::seed::Seed;

use super::super::*;
use super::{syncing, toward_cloud};
use crate::answers::carried_cloud::{Dav, a_session};
use crate::leaving::{owed_to, owing};
use crate::reaching::{Locked, seed_secrets};

struct Machine {
    session: std::sync::Arc<Mutex<Session>>,
    _home: tempfile::TempDir,
}

impl std::ops::Deref for Machine {
    type Target = Mutex<Session>;
    fn deref(&self) -> &Self::Target {
        &self.session
    }
}

fn machine() -> Machine {
    let home = tempfile::tempdir().unwrap();
    let session = a_session(home.path());
    syncing(&session, Sync::alone());
    held(&session).take_a_seat().unwrap();
    Machine {
        session,
        _home: home,
    }
}

fn store_of(one: &Mutex<Session>) -> String {
    tisty_core::store::identity(held(one).paths.store()).unwrap()
}

fn seed(n: u8) -> Seed {
    Seed::from_bytes(&[n; 32])
}

fn named(one: &Mutex<Session>, n: u8) -> String {
    CloudKey::of(&seed(n)).named_for(&store_of(one))
}

fn seed_scope(one: &Mutex<Session>) -> String {
    format!("identity-{}", store_of(one))
}

fn phrase(one: &Mutex<Session>, n: u8) {
    let said = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(seed(n).to_bytes().as_ref());
    seed_secrets(&seed_scope(one))
        .unwrap()
        .write("seed", &said)
        .unwrap();
    crate::identity::begun(&mut held(one), &seed(n)).unwrap();
}

fn phrase_gone(one: &Mutex<Session>) {
    seed_secrets(&seed_scope(one))
        .unwrap()
        .forget("seed")
        .unwrap();
}

fn log_sealed(one: &Mutex<Session>, n: u8) {
    let (cloud, key) = (store_of(one), named(one, n));
    held(one)
        .commit(Op::CloudSealed {
            s: cloud,
            k: Some(key),
        })
        .unwrap();
}

fn sealed_machine(n: u8) -> Machine {
    let one = machine();
    phrase(&one, n);
    log_sealed(&one, n);
    one
}

fn wrote(one: &Mutex<Session>, title: &str) {
    held(one)
        .commit(Op::TaskAdd {
            id: tisty_core::model::TaskId::generate(),
            d: tisty_core::event::TaskAdd::new(title, "a0"),
        })
        .unwrap();
}

fn filled(one: &Mutex<Session>) {
    wrote(one, "water the plants");
    crate::answers::papers::doc_made(&mut held(one), None, None, false).unwrap();
    let data = held(one).paths.data().to_path_buf();
    let source = data.join("source-note.txt");
    std::fs::write(&source, b"invented bytes").unwrap();
    let kept = tisty_core::attach::keep(&source, &data, tisty_core::attach::COPIED_IN_DOC).unwrap();
    held(one)
        .commit(kept.told(tisty_core::attach::Via::Window))
        .unwrap();
}

fn titles(one: &Mutex<Session>) -> Vec<String> {
    let mut session = held(one);
    session.reload().unwrap();
    let mut all: Vec<String> = session
        .state
        .tasks
        .values()
        .map(|task| task.title.clone())
        .collect();
    all.sort();
    all
}

fn shifted(end: &Ends) -> Result<Shift, tisty_carrier::Trouble> {
    tisty_carrier::shift(
        end.from.as_deref(),
        end.to.as_deref(),
        &end.here,
        &end.alive,
        &mut |_| {},
    )
}

// The steps of `moving` that need no window; `before_telling` runs once all is home and across.
fn moved_but(one: &Mutex<Session>, toward: &Toward, before_telling: impl FnOnce()) -> bool {
    let end = ends(one, toward).unwrap();
    assert_eq!(shifted(&end), Ok(Shift::Ready));
    held(one).reload().unwrap();
    before_telling();
    let Ends {
        from,
        to,
        way,
        keyed,
        unsealed,
        joins,
        ..
    } = end;
    let after = moved_in(&mut held(one), &way, to, Opened { keyed, unsealed }, joins).unwrap();
    let paths = held(one).paths.clone();
    delivered(&paths, after, from)
}

fn moved(one: &Mutex<Session>, toward: &Toward) {
    assert!(moved_but(one, toward, || {}));
}

fn vouches_for(by: &Mutex<Session>, of: &Mutex<Session>) {
    let (key, device) = {
        let of = held(of);
        let device = of.config.device_id.clone();
        (
            tisty_core::signing::mine(&of.paths, &device).unwrap(),
            device,
        )
    };
    let data = held(by).paths.data().to_path_buf();
    tisty_core::vouched::confirm(&data, &device, &tisty_core::signing::shown(&key));
}

fn a_round(one: &Mutex<Session>) {
    tauri::async_runtime::block_on(crate::identity::seal_the_cloud(one));
    let (carrier, here, alive) = {
        let session = held(one);
        (
            session.carrying().ok().unwrap(),
            session.here(),
            session.alive(),
        )
    };
    Syncing::by(carrier, Consumer::Person)
        .round(
            &here,
            Round {
                way: Way::Both,
                alive: &alive,
                holds: Holds::Everywhere,
                saying: &mut |_| {},
            },
        )
        .unwrap();
}

fn all_sealed(dav: &Dav) {
    let stored = dav.stored();
    let clear: Vec<&String> = stored
        .keys()
        .filter(|name| {
            name.starts_with("docs/")
                || name.starts_with("attachments/")
                || name
                    .strip_prefix("store/")
                    .is_some_and(|rest| rest.contains('/'))
        })
        .collect();
    assert!(clear.is_empty(), "copies in the clear: {clear:?}");
    for top in ["sealed/docs/", "sealed/store/", "sealed/attachments/"] {
        assert!(
            stored.keys().any(|name| name.starts_with(top)),
            "nothing under {top}: {:?}",
            stored.keys().collect::<Vec<_>>()
        );
    }
    let word = String::from_utf8(stored[tisty_carrier::NAMED].clone()).unwrap();
    assert!(word.contains("sealed = "), "{word}");
}

fn refusal(one: &Mutex<Session>, toward: &Toward) -> Option<&'static str> {
    ends(one, toward)
        .err()
        .map(|halted| Refusal::from(halted).code)
}

#[test]
fn a_sealed_store_with_no_key_here_is_not_moved_and_nothing_is_copied() {
    let dav = Dav::serving();
    let one = machine();
    filled(&one);
    log_sealed(&one, 7);

    assert_eq!(refusal(&one, &toward_cloud(&dav.at)), Some("moveNeedsKey"));

    assert!(dav.stored().is_empty());
}

#[test]
fn the_key_in_use_in_the_cloud_being_left_seals_the_next_one() {
    let (old, new) = (Dav::serving(), Dav::serving());
    let one = sealed_machine(7);
    filled(&one);
    moved(&one, &toward_cloud(&old.at));
    phrase_gone(&one);

    let end = ends(&one, &toward_cloud(&new.at)).ok().unwrap();

    let keyed = end.keyed.expect("the new cloud was opened with no key");
    assert_eq!(keyed.locked.at, new.at);
    assert_eq!(keyed.locked.named, named(&one, 7));
}

#[test]
fn the_phrase_gives_the_key_to_a_store_leaving_a_folder_or_syncing_nowhere() {
    let dav = Dav::serving();
    let room = tempfile::tempdir().unwrap();
    let one = sealed_machine(7);

    for way in [Sync::alone(), Sync::folder(room.path())] {
        syncing(&one, way.clone());

        let end = ends(&one, &toward_cloud(&dav.at)).ok().unwrap();

        let keyed = end.keyed.expect("the new cloud was opened with no key");
        assert_eq!(keyed.locked.named, named(&one, 7), "{way:?}");
    }
}

#[test]
fn a_phrase_the_log_does_not_name_moves_nothing() {
    let dav = Dav::serving();
    let one = machine();
    phrase(&one, 8);
    log_sealed(&one, 7);

    assert_eq!(
        refusal(&one, &toward_cloud(&dav.at)),
        Some("cloudOtherPhrase")
    );

    assert!(dav.stored().is_empty());
}

#[test]
fn an_empty_cloud_ends_sealed_and_the_next_round_goes_through() {
    let dav = Dav::serving();
    let one = sealed_machine(7);
    filled(&one);

    moved(&one, &toward_cloud(&dav.at));

    all_sealed(&dav);
    wrote(&one, "after the move");
    a_round(&one);
    all_sealed(&dav);
}

// What `cloud_wipe` does to a cloud left behind.
fn wiped(one: &Mutex<Session>, at: &CloudAt) {
    let keyed = crate::keying::key_left(one, at).unwrap();
    let (carrier, here, alive) = {
        let session = held(one);
        (
            session.reach.apart_with(at, keyed.as_ref()).unwrap(),
            session.here(),
            session.alive(),
        )
    };
    all_home(&*carrier, &here, &alive).unwrap();
    emptied(
        &*carrier,
        &tisty_carrier::vouched_for(&here),
        &mut |_, _| {},
    )
    .unwrap();
}

#[test]
fn a_cloud_holding_only_the_word_and_the_mark_ends_sealed_and_loses_the_word() {
    let dav = Dav::serving();
    let one = sealed_machine(7);
    filled(&one);
    moved(&one, &toward_cloud(&dav.at));
    a_round(&one);
    moved(&one, &Toward::Alone);
    wiped(&one, &dav.at);
    // As the next round does: a computer syncing nowhere holds no key.
    tauri::async_runtime::block_on(crate::identity::seal_the_cloud(&one));
    assert_eq!(
        dav.stored().keys().collect::<Vec<_>>(),
        [tisty_core::moved::NAMED, "sealed/sealed.mark"]
    );

    moved(&one, &toward_cloud(&dav.at));

    assert!(
        !dav.stored().contains_key(tisty_core::moved::NAMED),
        "the word that everyone moved away stayed"
    );
    all_sealed(&dav);
}

#[test]
fn a_cloud_already_sealed_with_this_key_goes_on() {
    let dav = Dav::serving();
    let one = sealed_machine(7);
    filled(&one);
    moved(&one, &toward_cloud(&dav.at));
    moved(&one, &Toward::Alone);
    wrote(&one, "while away");

    moved(&one, &toward_cloud(&dav.at));

    all_sealed(&dav);
}

#[test]
fn a_cloud_sealed_with_another_phrase_is_refused_and_left_as_it_was() {
    let dav = Dav::serving();
    let theirs = sealed_machine(8);
    filled(&theirs);
    moved(&theirs, &toward_cloud(&dav.at));
    let before = dav.stored();
    let one = machine();
    std::fs::write(
        held(&one).paths.store().join(tisty_core::store::MARKER),
        store_of(&theirs),
    )
    .unwrap();
    phrase(&one, 7);
    log_sealed(&one, 7);
    filled(&one);

    let end = ends(&one, &toward_cloud(&dav.at)).ok().unwrap();

    let refused = shifted(&end);

    assert!(
        matches!(refused, Err(tisty_carrier::Trouble::OtherPhrase(_))),
        "{refused:?}"
    );
    assert_eq!(dav.stored(), before);
}

fn refused_as_clear(files: &[(&str, &[u8])]) {
    let dav = Dav::serving();
    let one = sealed_machine(7);
    let device = held(&one).config.device_id.0.clone();
    let mine = device.strip_prefix("dev_").unwrap();
    for (name, body) in files {
        dav.put(&name.replace("{me}", mine), body);
    }
    let before = dav.stored();

    let refused = ends(&one, &toward_cloud(&dav.at))
        .err()
        .map(Refusal::from)
        .expect("the move went on beside copies in the clear");

    assert_eq!(
        (refused.code, refused.name),
        ("moveToClear", Some(dav.at.shown().to_string()))
    );
    assert_eq!(dav.stored(), before);
}

#[test]
fn a_cloud_that_says_it_is_plain_is_not_moved_to() {
    refused_as_clear(&[
        (tisty_carrier::NAMED, b"shape = 3\n"),
        ("docs/{me}-0001.md", b"# Old plan\n"),
    ]);
}

#[test]
fn a_cloud_with_no_word_but_a_document_of_ours_is_not_moved_to() {
    refused_as_clear(&[("docs/{me}-0001.md", b"# Old plan\n")]);
}

#[test]
fn a_cloud_with_only_the_person_s_own_files_is_moved_to() {
    let dav = Dav::serving();
    let one = sealed_machine(7);
    dav.put("docs/carta.pdf", b"a letter");
    dav.put("notas.txt", b"a list");

    assert_eq!(refusal(&one, &toward_cloud(&dav.at)), None);
}

#[test]
fn a_second_machine_with_the_same_phrase_joins_the_cloud_the_first_one_filled() {
    let dav = Dav::serving();
    let (one, two) = (machine(), machine());
    std::fs::write(
        held(&two).paths.store().join(tisty_core::store::MARKER),
        store_of(&one),
    )
    .unwrap();
    for each in [&one, &two] {
        phrase(each, 7);
        log_sealed(each, 7);
    }
    vouches_for(&one, &two);
    vouches_for(&two, &one);
    wrote(&one, "from the first");
    wrote(&two, "from the second");
    moved(&one, &toward_cloud(&dav.at));

    moved(&two, &toward_cloud(&dav.at));

    a_round(&two);
    a_round(&one);
    let both = ["from the first", "from the second"];
    assert_eq!(titles(&one), both);
    assert_eq!(titles(&two), both);
}

#[test]
fn a_word_owed_to_a_sealed_cloud_lands_on_the_retry() {
    let dav = Dav::serving();
    let one = sealed_machine(7);
    filled(&one);
    moved(&one, &toward_cloud(&dav.at));
    let told = moved_but(&one, &Toward::Alone, || dav.down(true));
    let paths = held(&one).paths.clone();
    assert!(!told && owed_to(&paths, &dav.at.account));
    dav.down(false);

    let owed = {
        let session = held(&one);
        owing(&session.paths, &session.reach, session.config.sync.as_ref())
    };
    let landed: Vec<bool> = owed
        .into_iter()
        .map(|owed| owed.opened(&one).delivered())
        .collect();

    assert_eq!(landed, [true]);
    assert!(!owed_to(&paths, &dav.at.account));
}

#[test]
fn the_new_account_is_read_with_the_key_as_soon_as_the_move_ends() {
    let (old, new) = (Dav::serving(), Dav::serving());
    let one = sealed_machine(7);
    filled(&one);
    moved(&one, &toward_cloud(&old.at));

    moved(&one, &toward_cloud(&new.at));

    let expected = Locked {
        at: new.at.clone(),
        cloud: store_of(&one),
        named: named(&one, 7),
    };
    assert_eq!(held(&one).reach.sealed(), Some(expected));
}

// Copies in the clear, and the signed word of a machine the log seats that `cloud` went back to plain.
fn decrypted_there(one: &Mutex<Session>, dav: &Dav, cloud: &str) {
    dav.put(tisty_carrier::NAMED, b"shape = 3\n");
    let mut session = held(one);
    let device = session.config.device_id.clone();
    let signer = tisty_core::signing::mine(&session.paths, &device).unwrap();
    std::sync::Arc::make_mut(&mut session.state).keys.insert(
        device.clone(),
        tisty_core::signing::shown_of(&signer.verifying_key()),
    );
    let at = session.state.sealed_at[cloud] + 60;
    let key = session.state.sealed[cloud].clone();
    let notice = Unsealed::signed(cloud, &key, &device.0, &signer, at);
    let home = session.reach.home_of(&dav.at);
    let plain = crate::reaching::plain_at(&home, &dav.at).unwrap();
    tisty_carrier::knock::said_unsealed(&*plain, &home, &notice).unwrap();
}

#[test]
fn a_cloud_another_machine_turned_back_to_plain_is_moved_to_in_the_clear() {
    let (old, new) = (Dav::serving(), Dav::serving());
    let one = sealed_machine(7);
    filled(&one);
    moved(&one, &toward_cloud(&old.at));
    decrypted_there(&one, &new, &store_of(&one));

    let end = ends(&one, &toward_cloud(&new.at)).unwrap();

    assert!(end.keyed.is_none());
    assert_eq!(sealing_after(&held(&one), &end), Some("opened"));
    moved(&one, &toward_cloud(&new.at));
    wrote(&one, "after the move");
    a_round(&one);
    assert!(!new.stored().keys().any(|name| name.starts_with("sealed/")));
}

#[test]
fn looking_at_a_move_to_a_decrypted_cloud_leaves_the_key_of_the_one_in_use() {
    let (old, new) = (Dav::serving(), Dav::serving());
    let one = sealed_machine(7);
    filled(&one);
    moved(&one, &toward_cloud(&old.at));
    decrypted_there(&one, &new, &store_of(&one));

    ends(&one, &toward_cloud(&new.at)).unwrap();

    assert_eq!(held(&one).reach.unsealed(), None);
    wrote(&one, "still here");
    a_round(&one);
    all_sealed(&old);
}

#[test]
fn a_notice_about_another_cloud_opens_no_move_in_the_clear() {
    let dav = Dav::serving();
    let one = sealed_machine(7);
    held(&one)
        .commit(Op::CloudSealed {
            s: "store_taken_in".into(),
            k: Some("its-key".into()),
        })
        .unwrap();
    decrypted_there(&one, &dav, "store_taken_in");

    assert_eq!(refusal(&one, &toward_cloud(&dav.at)), Some("moveToClear"));
}

fn unnamed_in_the_log(one: &Mutex<Session>) {
    let mut session = held(one);
    let state = std::sync::Arc::make_mut(&mut session.state);
    state.sealed.clear();
    state.sealed_at.clear();
}

#[test]
fn a_sealed_cloud_the_log_does_not_name_here_still_seals_the_next_one() {
    let (old, new) = (Dav::serving(), Dav::serving());
    let one = sealed_machine(7);
    filled(&one);
    moved(&one, &toward_cloud(&old.at));
    unnamed_in_the_log(&one);

    let end = ends(&one, &toward_cloud(&new.at)).unwrap();

    assert_eq!(end.keyed.unwrap().locked.named, named(&one, 7));

    held(&one).reach.seal_with(None);
    assert_eq!(refusal(&one, &toward_cloud(&new.at)), Some("moveNeedsKey"));
}

#[test]
fn a_new_place_that_does_not_answer_for_now_puts_the_move_off() {
    let dav = Dav::serving();
    let one = sealed_machine(7);
    let toward = toward_cloud(&dav.at);
    dav.down(true);

    let halted = ends(&one, &toward).err().unwrap();
    let paths = held(&one).paths.clone();

    assert!(matches!(
        put_off(&paths, &toward, halted).ok().unwrap(),
        Moving::Waiting {
            reason: Some("troubled"),
            ..
        }
    ));
    assert!(pending_cloud(&paths).is_some_and(|at| at.account == dav.at.account));
}

#[test]
fn the_cloud_in_use_is_named_as_such_and_never_as_one_to_empty() {
    let dav = Dav::serving();
    let one = sealed_machine(7);
    dav.put(tisty_carrier::NAMED, b"shape = 3\n");
    syncing(&one, Sync::cloud(dav.at.clone()));

    assert_eq!(refusal(&one, &toward_cloud(&dav.at)), Some("moveSamePlace"));
}

#[test]
fn a_plan_says_copies_stay_sealed_in_a_cloud_and_not_in_a_folder() {
    let (dav, room) = (Dav::serving(), tempfile::tempdir().unwrap());
    let folder = Toward::Folder {
        at: room.path().display().to_string(),
    };
    let said = |one: &Mutex<Session>, toward: &Toward| {
        let end = ends(one, toward).unwrap();
        sealing_after(&held(one), &end)
    };
    let (sealed, plain) = (sealed_machine(7), machine());

    assert_eq!(said(&sealed, &toward_cloud(&dav.at)), Some("kept"));
    assert_eq!(said(&sealed, &folder), Some("lost"));
    assert_eq!(said(&plain, &toward_cloud(&dav.at)), None);
    assert_eq!(said(&plain, &folder), None);
}

#[test]
fn a_store_the_log_never_sealed_moves_in_the_clear() {
    let dav = Dav::serving();
    let one = machine();
    phrase(&one, 7);
    filled(&one);

    let end = ends(&one, &toward_cloud(&dav.at)).ok().unwrap();
    assert!(end.keyed.is_none());
    assert_eq!(shifted(&end), Ok(Shift::Ready));

    let stored = dav.stored();
    assert!(!stored.keys().any(|name| name.starts_with("sealed/")));
    for top in ["docs/", "store/", "attachments/"] {
        assert!(stored.keys().any(|name| name.starts_with(top)), "{top}");
    }
}
