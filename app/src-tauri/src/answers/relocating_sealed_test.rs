use base64::Engine;
use tisty_carrier::{Consumer, Round, Shift, Syncing, Way};
use tisty_core::Op;
use tisty_core::config::Holds;
use tisty_share_proto::cloud::{CloudKey, turn_named};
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

fn halfway(
    end: &Ends,
    from: Option<tisty_carrier::Shared>,
    to: Option<tisty_carrier::Shared>,
) -> Result<Shift, tisty_carrier::Trouble> {
    tisty_carrier::shift(
        from.as_deref(),
        to.as_deref(),
        &end.here,
        &end.alive,
        &mut |_| {},
    )
}

fn shifted(end: &Ends) -> Result<Shift, tisty_carrier::Trouble> {
    halfway(end, end.from.clone(), end.to.clone())
}

// The steps of `moving` that need no window, up to all being home and across.
fn across(one: &Mutex<Session>, toward: &Toward) -> Result<Ends, Refusal> {
    let mut end = ends(one, toward).map_err(Refusal::from)?;
    let mut from = end.from.clone();
    if from.is_some() && end.to.is_some() {
        assert_eq!(halfway(&end, from.take(), None), Ok(Shift::Ready));
        held(one).reload().unwrap();
        end = ends(one, toward).map_err(Refusal::from)?;
    }
    assert_eq!(halfway(&end, from, end.to.clone()), Ok(Shift::Ready));
    held(one).reload().unwrap();
    Ok(end)
}

// `before_telling` runs once all is home and across.
fn moved_but(one: &Mutex<Session>, toward: &Toward, before_telling: impl FnOnce()) -> bool {
    let end = across(one, toward).unwrap();
    before_telling();
    let Ends {
        from,
        to,
        way,
        opened,
        joins,
        ..
    } = end;
    let after = moved_in(&mut held(one), &way, to, opened, joins).unwrap();
    settled_in(one, &way, after, from)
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
    let refused = tried_round(one);
    assert_eq!(refused, None);
}

// What keeps a round from going through, whether it is refused at the door or by the place itself.
fn tried_round(one: &Mutex<Session>) -> Option<String> {
    tauri::async_runtime::block_on(crate::identity::seal_the_cloud(one));
    let (carrier, here, alive) = {
        let session = held(one);
        let carrier = match session.carrying() {
            Ok(carrier) => carrier,
            Err(refused) => return Some(refused.code.to_string()),
        };
        (carrier, session.here(), session.alive())
    };
    let done = Syncing::by(carrier, Consumer::Person).round(
        &here,
        Round {
            way: Way::Both,
            alive: &alive,
            holds: Holds::Everywhere,
            saying: &mut |_| {},
        },
    );
    match done {
        Ok(moved) => moved.refused.map(|trouble| trouble.code().to_string()),
        Err(trouble) => Some(trouble.code().to_string()),
    }
}

fn in_the_clear(dav: &Dav) -> Vec<String> {
    dav.stored()
        .into_keys()
        .filter(|name| {
            name.starts_with("docs/")
                || name.starts_with("attachments/")
                || name
                    .strip_prefix("store/")
                    .is_some_and(|rest| rest.contains('/'))
        })
        .collect()
}

fn all_sealed(dav: &Dav) {
    let stored = dav.stored();
    let clear = in_the_clear(dav);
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

    let keyed = end
        .opened
        .how
        .keyed()
        .expect("the new cloud was opened with no key");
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

        let keyed = end
            .opened
            .how
            .keyed()
            .expect("the new cloud was opened with no key");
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
    let opening = crate::keying::opening_left(one, at).unwrap();
    let (carrier, here, alive) = {
        let session = held(one);
        (
            session.reach.apart(at, &opening).unwrap(),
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
    assert_eq!(
        held(&one).reach.keyed().map(|one| one.locked),
        Some(expected)
    );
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

    assert!(end.opened.how.keyed().is_none());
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

    assert_eq!(end.opened.how.keyed().unwrap().locked.named, named(&one, 7));

    held(&one).reach.seal_with(None);
    phrase_gone(&one);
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
    assert!(end.opened.how.keyed().is_none());
    assert_eq!(shifted(&end), Ok(Shift::Ready));

    let stored = dav.stored();
    assert!(!stored.keys().any(|name| name.starts_with("sealed/")));
    for top in ["docs/", "store/", "attachments/"] {
        assert!(stored.keys().any(|name| name.starts_with(top)), "{top}");
    }
}

fn of_one_store(one: &Mutex<Session>, two: &Mutex<Session>) {
    std::fs::write(
        held(two).paths.store().join(tisty_core::store::MARKER),
        store_of(one),
    )
    .unwrap();
}

#[test]
fn a_cloud_that_began_to_be_sealed_before_the_move_heard_of_it_is_left_for_a_sealed_one() {
    let (old, new) = (Dav::serving(), Dav::serving());
    let (one, two) = (machine(), machine());
    of_one_store(&one, &two);
    phrase(&one, 7);
    phrase(&two, 7);
    vouches_for(&one, &two);
    vouches_for(&two, &one);
    filled(&one);
    moved(&one, &toward_cloud(&old.at));
    moved(&two, &toward_cloud(&old.at));
    a_round(&one);
    old.put(
        tisty_carrier::NAMED,
        b"shape = 3\nsealing = \"copying:seal:dev_b:1\"\n",
    );
    a_round(&two);
    log_sealed(&two, 7);
    a_round(&two);
    assert!(held(&one).state.sealed.is_empty());

    moved(&one, &toward_cloud(&new.at));

    all_sealed(&new);
    a_round(&one);
    all_sealed(&new);
}

#[test]
fn a_new_cloud_chosen_with_two_sealed_ones_in_the_log_is_sealed_with_the_store_s_own_key() {
    let dav = Dav::serving();
    let one = sealed_machine(7);
    filled(&one);
    held(&one)
        .commit(Op::CloudSealed {
            s: "a_store_taken_in".into(),
            k: Some("its-key".into()),
        })
        .unwrap();
    syncing(&one, Sync::cloud(dav.at.clone()));

    a_round(&one);

    all_sealed(&dav);
}

// What `of` writes waits at `by`, as when it joined later and nobody has answered for it yet.
fn held_back(by: &Mutex<Session>, of: &Mutex<Session>) {
    let device = held(of).config.device_id.clone();
    let mut session = held(by);
    std::fs::remove_file(session.paths.data().join(".keys-confirmed")).unwrap();
    std::fs::remove_dir_all(session.paths.store().join(&device.0)).unwrap();
    session.reload().unwrap();
}

// A new machine is handed the key while whoever sealed the cloud is still not confirmed there, so its log names no seal.
#[test]
fn a_sealed_cloud_the_log_never_named_is_remembered_once_it_is_left() {
    let (old, new, chosen, last) = (
        Dav::serving(),
        Dav::serving(),
        Dav::serving(),
        Dav::serving(),
    );
    let (one, two) = (sealed_machine(7), machine());
    of_one_store(&one, &two);
    filled(&one);
    filled(&two);
    moved(&one, &toward_cloud(&old.at));
    syncing(&two, Sync::cloud(old.at.clone()));
    tried_round(&two);
    let cloud = store_of(&one);
    crate::handed::kept_for(&two, &cloud, &CloudKey::of(&seed(7))).unwrap();
    a_round(&two);
    held_back(&two, &one);
    assert!(held(&two).state.sealed.is_empty());

    moved(&two, &Toward::Alone);
    assert!(held(&two).state.sealed.is_empty());
    moved(&two, &toward_cloud(&new.at));
    all_sealed(&new);

    moved(&two, &Toward::Alone);
    syncing(&two, Sync::cloud(chosen.at.clone()));
    a_round(&two);
    all_sealed(&chosen);

    moved(&two, &Toward::Alone);
    held(&two).keep(|config| config.key_handed = None).unwrap();
    crate::handed::forget(&cloud);
    phrase_gone(&one);
    tauri::async_runtime::block_on(crate::identity::seal_the_cloud(&two));
    assert_eq!(refusal(&two, &toward_cloud(&last.at)), Some("moveNeedsKey"));
    syncing(&two, Sync::cloud(last.at.clone()));
    assert_eq!(tried_round(&two).as_deref(), Some("cloudSealed"));
    assert!(last.stored().is_empty());
}

#[test]
fn a_sealed_cloud_read_with_the_phrase_alone_is_remembered_once_it_is_left() {
    let (old, new) = (Dav::serving(), Dav::serving());
    let one = sealed_machine(7);
    filled(&one);
    moved(&one, &toward_cloud(&old.at));
    let known = held(&one).paths.private().join("sealed.json");
    let _ = std::fs::remove_file(&known);

    moved_but(&one, &Toward::Alone, || unnamed_in_the_log(&one));

    assert!(known.is_file());
    assert!(held(&one).state.sealed.is_empty());
    let end = ends(&one, &toward_cloud(&new.at)).unwrap();
    assert!(end.opened.how.keyed().is_some());
}

#[test]
fn a_cloud_a_machine_got_stuck_in_unsealed_is_written_again_while_it_is_sealed_where_it_stands() {
    use tisty_carrier::{Turn, Turning};
    let dav = Dav::serving();
    let one = machine();
    phrase(&one, 7);
    filled(&one);
    moved(&one, &toward_cloud(&dav.at));
    log_sealed(&one, 7);
    assert_eq!(tried_round(&one).as_deref(), Some("unsealed"));
    let (home, device) = {
        let session = held(&one);
        let device = session.config.device_id.0.clone();
        (session.reach.home_of(&dav.at), device)
    };
    let plain = crate::reaching::plain_at(&home, &dav.at).unwrap();
    let key = CloudKey::of(&seed(7));

    let turning = Turning::begin(plain, &home, key, &store_of(&one), &device, Turn::On);

    assert!(turning.is_ok());
    wrote(&one, "while it is being sealed");
    a_round(&one);
    let new = Dav::serving();
    assert!(
        ends(&one, &toward_cloud(&new.at))
            .unwrap()
            .opened
            .how
            .keyed()
            .is_some()
    );
}

type Into = (&'static str, fn(&Mutex<Session>, &Dav));

// Every way the window has into a cloud that ends with this machine writing there.
const WAYS: [Into; 5] = [
    ("chosen while syncing nowhere", |one, dav| {
        syncing(one, Sync::cloud(dav.at.clone()));
        tried_round(one);
    }),
    ("moved to from this computer alone", |one, dav| {
        carried_to(one, dav);
    }),
    ("moved to from a folder", |one, dav| {
        let room = tempfile::tempdir().unwrap();
        syncing(one, Sync::folder(room.path()));
        carried_to(one, dav);
    }),
    ("moved to from another cloud", |one, dav| {
        let before = Dav::serving();
        carried_to(one, &before);
        carried_to(one, dav);
        assert_eq!(in_the_clear(&before).is_empty(), knows(one));
    }),
    ("taken up again after a while alone", |one, dav| {
        carried_to(one, dav);
        syncing(one, Sync::alone());
        wrote(one, "while alone");
        syncing(one, Sync::cloud(dav.at.clone()));
        tried_round(one);
    }),
];

fn knows(one: &Mutex<Session>) -> bool {
    crate::keying::knows_a_seal(&held(one))
}

fn carried_to(one: &Mutex<Session>, dav: &Dav) {
    if ends(one, &toward_cloud(&dav.at)).is_ok() {
        moved(one, &toward_cloud(&dav.at));
    }
    tried_round(one);
}

#[test]
fn no_way_into_a_cloud_sends_a_sealed_store_there_in_the_clear() {
    for (said, way) in WAYS {
        let dav = Dav::serving();
        let one = sealed_machine(7);
        filled(&one);

        way(&one, &dav);

        assert_eq!(in_the_clear(&dav), Vec::<String>::new(), "{said}");
        assert!(
            dav.stored()
                .keys()
                .any(|name| name.starts_with("sealed/store/")),
            "{said}: nothing went up"
        );
    }
}

#[test]
fn no_way_into_a_cloud_sends_a_sealed_store_there_without_its_key() {
    for (said, way) in WAYS {
        let dav = Dav::serving();
        let one = machine();
        filled(&one);
        log_sealed(&one, 7);

        way(&one, &dav);

        assert_eq!(in_the_clear(&dav), Vec::<String>::new(), "{said}");
    }
}

#[test]
fn whoever_never_sealed_syncs_in_the_clear_by_every_way() {
    for (said, way) in WAYS {
        for with_a_phrase in [false, true] {
            let dav = Dav::serving();
            let one = machine();
            if with_a_phrase {
                phrase(&one, 7);
            }
            filled(&one);

            way(&one, &dav);
            wrote(&one, "one more");
            a_round(&one);

            let stored = dav.stored();
            for top in ["docs/", "store/dev_", "attachments/"] {
                assert!(
                    stored.keys().any(|name| name.starts_with(top)),
                    "{said}: {top}"
                );
            }
            assert!(
                !stored.keys().any(|name| name.starts_with("sealed/")),
                "{said}"
            );
        }
    }
}

#[test]
fn a_store_decrypted_on_purpose_syncs_in_the_clear_again() {
    let (old, new) = (Dav::serving(), Dav::serving());
    let one = sealed_machine(7);
    filled(&one);
    moved(&one, &toward_cloud(&old.at));
    a_round(&one);
    moved(&one, &Toward::Alone);
    let cloud = store_of(&one);

    held(&one)
        .commit(Op::CloudSealed { s: cloud, k: None })
        .unwrap();
    syncing(&one, Sync::cloud(new.at.clone()));
    a_round(&one);

    assert!(!in_the_clear(&new).is_empty());
}

const COPYING: &[u8] = b"shape = 3\nsealing = \"copying:seal:dev_b:1\"\n";
const CLOSED: &[u8] = b"shape = 3\nsealing = \"closed:dev_b:1\"\n";

// A cloud in use, plain so far, whose word another machine changed and whose log still says nothing of it.
fn turning_unheard(old: &Dav, word: &[u8]) -> Machine {
    let one = machine();
    filled(&one);
    moved(&one, &toward_cloud(&old.at));
    a_round(&one);
    old.put(tisty_carrier::NAMED, word);
    tried_round(&one);
    assert!(held(&one).state.sealed.is_empty());
    one
}

#[test]
fn no_move_goes_in_the_clear_while_the_cloud_in_use_turns() {
    for word in [COPYING, CLOSED] {
        let (old, new) = (Dav::serving(), Dav::serving());
        let one = turning_unheard(&old, word);

        assert_eq!(
            refusal(&one, &toward_cloud(&new.at)),
            Some("moveWhileSealing")
        );
        assert!(new.stored().is_empty());

        old.put(tisty_carrier::NAMED, b"shape = 3\n");
        a_round(&one);
        moved(&one, &toward_cloud(&new.at));
        assert!(!in_the_clear(&new).is_empty(), "held back for good");
    }
}

#[test]
fn a_cloud_left_while_it_was_being_sealed_is_remembered_as_sealed() {
    let (old, new) = (Dav::serving(), Dav::serving());
    let one = turning_unheard(&old, COPYING);

    moved(&one, &Toward::Alone);
    syncing(&one, Sync::cloud(new.at.clone()));

    assert_eq!(tried_round(&one).as_deref(), Some("cloudSealed"));
    assert!(new.stored().is_empty());
}

#[test]
fn a_seal_seen_as_the_cloud_was_left_outlives_a_word_that_it_was_plain_before() {
    for ahead in [0, 3600] {
        let (old, new) = (Dav::serving(), Dav::serving());
        let one = sealed_machine(7);
        filled(&one);
        moved(&one, &toward_cloud(&old.at));
        a_round(&one);
        let cloud = store_of(&one);

        moved_but(&one, &Toward::Alone, || {
            unnamed_in_the_log(&one);
            let mut session = held(&one);
            std::sync::Arc::make_mut(&mut session.state)
                .unsealed_at
                .insert(cloud, crate::keying::now() + ahead);
        });

        let end = ends(&one, &toward_cloud(&new.at)).unwrap();
        assert!(end.opened.how.keyed().is_some(), "{ahead} s ahead");
        syncing(&one, Sync::cloud(new.at.clone()));
        a_round(&one);
        all_sealed(&new);
    }
}

#[test]
fn the_phrase_typed_later_seals_the_next_cloud_when_the_key_of_the_one_left_had_no_name() {
    let (old, new, chosen) = (Dav::serving(), Dav::serving(), Dav::serving());
    let one = turning_unheard(&old, COPYING);
    moved(&one, &Toward::Alone);
    assert_eq!(refusal(&one, &toward_cloud(&new.at)), Some("moveNeedsKey"));

    phrase(&one, 7);
    held(&one).reach.tried_for(None);

    moved(&one, &toward_cloud(&new.at));
    all_sealed(&new);
    moved(&one, &Toward::Alone);
    syncing(&one, Sync::cloud(chosen.at.clone()));
    a_round(&one);
    all_sealed(&chosen);
}

#[test]
fn a_long_move_stops_when_another_machine_begins_to_seal_the_cloud_it_leaves() {
    let (old, new) = (Dav::serving(), Dav::serving());
    let one = machine();
    filled(&one);
    moved(&one, &toward_cloud(&old.at));
    a_round(&one);
    let end = ends(&one, &toward_cloud(&new.at)).unwrap();
    assert!(end.opened.how.keyed().is_none());

    old.put(tisty_carrier::NAMED, COPYING);
    let stopped = halfway(&end, None, end.to.clone()).unwrap_err();

    assert_eq!(why_ended(&one, &end, stopped), ("moveWhileSealing", None));
    assert_eq!(in_the_clear(&new), Vec::<String>::new());
}

fn why_ended(
    one: &Mutex<Session>,
    end: &Ends,
    trouble: tisty_carrier::Trouble,
) -> (&'static str, Option<String>) {
    let sent = end.sent.load(Ordering::Acquire);
    let refusal = why_stopped(one, &end.way, trouble, sent);
    (refusal.code, refusal.name)
}

#[test]
fn a_move_stopped_after_copies_went_says_where_they_stayed_in_the_clear() {
    let (old, new) = (Dav::serving(), Dav::serving());
    let one = machine();
    filled(&one);
    moved(&one, &toward_cloud(&old.at));
    a_round(&one);
    let toward = toward_cloud(&new.at);
    let end = ends(&one, &toward).unwrap();
    let device = held(&one).config.device_id.0.clone();
    let may = still_plain(&held(&one), &old.at, end.sent.clone()).unwrap();
    may().unwrap();
    let page = format!("docs/{}-0009.md", device.trim_start_matches("dev_"));
    new.put(&page, b"already sent");

    old.put(tisty_carrier::NAMED, COPYING);
    let stopped = halfway(&end, None, end.to.clone()).unwrap_err();

    let named = Some(new.at.shown().to_string());
    assert_eq!(
        why_ended(&one, &end, stopped),
        ("moveStoppedSealing", named)
    );

    tried_round(&one);
    let paths = held(&one).paths.clone();
    assert_eq!(refusal(&one, &toward), Some("moveWhileSealing"));
    pending_kept(&paths, Some(&toward));
    assert_eq!(refusal(&one, &toward), Some("moveStoppedSealing"));
}

#[test]
fn a_new_cloud_that_does_not_answer_is_said_to_hold_what_a_stopped_move_sent() {
    let (old, new) = (Dav::serving(), Dav::serving());
    let one = turning_unheard(&old, COPYING);
    let toward = toward_cloud(&new.at);
    let paths = held(&one).paths.clone();
    pending_kept(&paths, Some(&toward));
    assert_eq!(refusal(&one, &toward), Some("moveWhileSealing"));

    new.down(true);

    assert_eq!(refusal(&one, &toward), Some("moveStoppedSealing"));
    let unreachable = CloudAt {
        provider: GOOGLE.into(),
        ..new.at.clone()
    };
    assert_eq!(
        while_turning(&one, &unreachable, true).code,
        "moveStoppedSealingHidden"
    );
    assert_eq!(
        while_turning(&one, &unreachable, false).code,
        "moveWhileSealing"
    );
}

#[test]
fn a_move_in_the_clear_is_refused_where_the_cloud_it_leaves_cannot_be_watched() {
    let one = machine();
    let unknown = CloudAt {
        provider: "dropbox".into(),
        account: "1".into(),
        email: "ana@example.com".into(),
    };

    let watched = still_plain(&held(&one), &unknown, Arc::default());

    assert_eq!(watched.err().unwrap().code, "moveFromUnreachable");
}

// Sealed and left for this computer alone, and only then taken to a cloud the other machines had decrypted before that.
fn alone_after(old: &Dav, new: &Dav) -> Machine {
    let one = sealed_machine(7);
    filled(&one);
    moved(&one, &toward_cloud(&old.at));
    a_round(&one);
    let cloud = store_of(&one);
    sealed_long_ago(&one, &cloud);
    decrypted_there(&one, new, &cloud);
    moved_in(
        &mut held(&one),
        &Sync::alone(),
        None,
        Opened::by(Opening::Withheld),
        JOINS,
    )
    .unwrap()
    .done();
    one
}

const JOINS: Joins = Joins {
    rejoined: false,
    left: true,
};

fn sealed_long_ago(one: &Mutex<Session>, cloud: &str) {
    let mut session = held(one);
    crate::keying::let_be_plain(&session.paths, cloud);
    let long_ago = crate::keying::now() - 3600;
    std::sync::Arc::make_mut(&mut session.state)
        .sealed_at
        .insert(cloud.to_string(), long_ago);
}

#[test]
fn a_cloud_decrypted_before_this_machine_went_alone_is_moved_to_in_the_clear() {
    let (old, new) = (Dav::serving(), Dav::serving());
    let one = alone_after(&old, &new);

    let end = ends(&one, &toward_cloud(&new.at)).unwrap();
    assert_eq!(sealing_after(&held(&one), &end), Some("opened"));
    moved_in(&mut held(&one), &end.way, end.to, end.opened, end.joins)
        .unwrap()
        .done();

    a_round(&one);
    assert!(!in_the_clear(&new).is_empty());
}

#[test]
fn a_cloud_decrypted_before_this_machine_went_alone_is_chosen_in_the_clear_once_its_notice_is_read()
{
    let (old, new) = (Dav::serving(), Dav::serving());
    let one = alone_after(&old, &new);
    syncing(&one, Sync::cloud(new.at.clone()));
    assert!(tried_round(&one).is_some());

    let home = held(&one).reach.home_of(&new.at);
    let plain = crate::reaching::plain_at(&home, &new.at).unwrap();
    let notice = tisty_carrier::knock::unsealed_of(&*plain, &home)
        .unwrap()
        .unwrap();
    assert!(crate::unsealing::heard(&held(&one), &notice));

    a_round(&one);
    assert!(!in_the_clear(&new).is_empty());
}

#[test]
fn the_phrase_typed_later_seals_a_cloud_chosen_from_this_computer_alone() {
    let (old, chosen) = (Dav::serving(), Dav::serving());
    let one = turning_unheard(&old, COPYING);
    moved(&one, &Toward::Alone);
    syncing(&one, Sync::cloud(chosen.at.clone()));
    assert_eq!(tried_round(&one).as_deref(), Some("cloudSealed"));

    phrase(&one, 7);
    held(&one).reach.tried_for(None);
    a_round(&one);

    all_sealed(&chosen);
}

#[test]
fn a_cloud_decrypted_before_this_machine_followed_there_is_still_synced_in_the_clear() {
    let (old, new) = (Dav::serving(), Dav::serving());
    let one = sealed_machine(7);
    filled(&one);
    moved(&one, &toward_cloud(&old.at));
    a_round(&one);
    let cloud = store_of(&one);
    sealed_long_ago(&one, &cloud);
    decrypted_there(&one, &new, &cloud);
    let end = ends(&one, &toward_cloud(&new.at)).unwrap();
    assert!(end.opened.unsealed.is_some());

    moved_in(&mut held(&one), &end.way, end.to, end.opened, end.joins)
        .unwrap()
        .done();
    a_round(&one);

    assert!(!in_the_clear(&new).is_empty());
}

fn log_turned(one: &Mutex<Session>, n: u8, turned: u32) {
    let cloud = store_of(one);
    let named = CloudKey::of_turn(&seed(n), turned).named_for(&cloud);
    held(one)
        .commit(Op::CloudSealed {
            s: cloud,
            k: Some(named),
        })
        .unwrap();
}

fn turned_machine(n: u8, turned: u32) -> Machine {
    let one = machine();
    phrase(&one, n);
    log_turned(&one, n, turned);
    one
}

fn sealed_at_turn(dav: &Dav, cloud: &str, turned: u32) {
    let clear = in_the_clear(dav);
    assert!(clear.is_empty(), "copies in the clear: {clear:?}");
    let stored = dav.stored();
    let word = String::from_utf8(stored[tisty_carrier::NAMED].clone()).unwrap();
    assert!(
        word.contains(&format!("sealed = \"{cloud}.{turned}\"")),
        "{word}"
    );
    let folder = format!("sealed.{turned}/");
    let elsewhere: Vec<_> = stored
        .keys()
        .filter(|name| name.starts_with("sealed") && !name.starts_with(&folder))
        .collect();
    assert_eq!(elsewhere, ["sealed/sealed.mark"]);
    assert_eq!(
        stored["sealed/sealed.mark"],
        tisty_share_proto::cloud::mark_turned()
    );
}

#[test]
fn a_store_whose_key_changed_goes_on_with_that_key_in_every_cloud_it_moves_to() {
    let (first, second) = (Dav::serving(), Dav::serving());
    let one = turned_machine(7, 1);
    filled(&one);

    for dav in [&first, &second] {
        moved(&one, &toward_cloud(&dav.at));
        sealed_at_turn(dav, &store_of(&one), 1);
        wrote(&one, "after the move");
        a_round(&one);
        sealed_at_turn(dav, &store_of(&one), 1);
    }
    wiped(&one, &first.at);
    assert!(
        !first
            .stored()
            .keys()
            .any(|name| name.contains("/store/") || name.contains("/docs/")),
        "{:?}",
        first.stored().keys().collect::<Vec<_>>()
    );
}

#[test]
fn a_cloud_that_went_on_to_another_key_is_moved_to_with_that_one_and_never_with_one_before() {
    for (theirs, ours, goes) in [(1, 0, true), (1, 1, true), (0, 1, false)] {
        let dav = Dav::serving();
        let one = turned_machine(7, theirs);
        filled(&one);
        moved(&one, &toward_cloud(&dav.at));
        let two = machine();
        of_one_store(&one, &two);
        phrase(&two, 7);
        log_turned(&two, 7, ours);
        vouches_for(&two, &one);
        let before = dav.stored();

        if goes {
            moved(&two, &toward_cloud(&dav.at));
            a_round(&two);
            sealed_at_turn(&dav, &store_of(&one), 1);
            assert_eq!(titles(&two), ["water the plants"]);
        } else {
            assert_eq!(
                refusal(&two, &toward_cloud(&dav.at)),
                Some("moveToKeyBefore")
            );
            assert_eq!(dav.stored(), before);
        }
    }
}

// A computer of the same store whose log names the key of one phrase and that keeps another.
fn stranger_to(one: &Mutex<Session>) -> Machine {
    let two = machine();
    of_one_store(one, &two);
    phrase(&two, 8);
    log_turned(&two, 7, 0);
    filled(&two);
    two
}

#[test]
fn a_later_key_of_another_phrase_is_never_taken_for_the_next_one() {
    let dav = Dav::serving();
    let one = turned_machine(7, 1);
    filled(&one);
    moved(&one, &toward_cloud(&dav.at));
    let sealed = dav.stored();
    let two = stranger_to(&one);

    assert_eq!(
        refusal(&two, &toward_cloud(&dav.at)),
        Some("cloudOtherPhrase")
    );
    assert_eq!(dav.stored(), sealed);

    moved(&one, &Toward::Alone);
    wiped(&one, &dav.at);
    let emptied = dav.stored();

    assert_eq!(
        refusal(&two, &toward_cloud(&dav.at)),
        Some("cloudOtherPhrase")
    );
    assert_eq!(dav.stored(), emptied);
}

#[test]
fn a_cloud_whose_key_begins_to_change_while_all_comes_home_is_not_left() {
    let (old, new) = (Dav::serving(), Dav::serving());
    let one = sealed_machine(7);
    filled(&one);
    moved(&one, &toward_cloud(&old.at));
    a_round(&one);
    let toward = toward_cloud(&new.at);
    let end = ends(&one, &toward).ok().unwrap();
    let word = String::from_utf8(old.stored()[tisty_carrier::NAMED].clone()).unwrap();
    old.put(
        tisty_carrier::NAMED,
        format!("{word}sealing = \"rekey:copying:dev_b:1\"\n").as_bytes(),
    );

    let home = halfway(&end, end.from.clone(), None);

    assert_eq!(home, Ok(Shift::Ready));
    assert_eq!(refusal(&one, &toward), Some("cloudSealing"));
    assert!(new.stored().is_empty());
}

#[test]
fn a_cloud_with_a_changed_key_is_left_once_it_says_the_copy_before_is_gone_and_a_blip_puts_it_off()
{
    let dav = Dav::serving();
    let one = turned_machine(7, 1);
    filled(&one);
    moved(&one, &toward_cloud(&dav.at));
    a_round(&one);
    let turns = crate::sealing::Turns::default();
    let asked = || crate::rekeying::ready_to_leave(&one, &turns, &dav.at);
    let refused = |answer: Result<(), Halted>| answer.err().map(|why| Refusal::from(why).code);

    assert!(asked().is_ok());

    dav.down(true);
    let blip = asked();
    assert!(matches!(blip, Err(Halted::PutOff(_))), "{blip:?}");
    dav.down(false);

    dav.put(
        "sealed/store/dev_b/000001.tisty",
        b"left with the key before",
    );
    assert_eq!(refused(asked()), Some("cloudKeyLeft"));

    let word = String::from_utf8(dav.stored()[tisty_carrier::NAMED].clone()).unwrap();
    let turning = word.replace("rekey:resting", "rekey:copying:dev_b:1");
    assert_ne!(turning, word);
    dav.put(tisty_carrier::NAMED, turning.as_bytes());
    tried_round(&one);
    assert_eq!(refused(asked()), Some("cloudSealing"));
}

// Leaves `first` with the key it was born with, and goes on in `second` once the cloud's key changed.
fn left_before_its_key_changed(first: &Dav, second: &Dav) -> Machine {
    let one = sealed_machine(7);
    filled(&one);
    moved(&one, &toward_cloud(&first.at));
    a_round(&one);
    moved(&one, &Toward::Alone);
    log_turned(&one, 7, 1);
    moved(&one, &toward_cloud(&second.at));
    a_round(&one);
    sealed_at_turn(second, &store_of(&one), 1);
    one
}

#[test]
fn a_cloud_born_with_a_later_key_is_emptied_once_that_one_changed_too() {
    let (first, second) = (Dav::serving(), Dav::serving());
    let one = turned_machine(7, 1);
    filled(&one);
    moved(&one, &toward_cloud(&first.at));
    a_round(&one);
    sealed_at_turn(&first, &store_of(&one), 1);
    moved(&one, &Toward::Alone);
    log_turned(&one, 7, 2);
    moved(&one, &toward_cloud(&second.at));

    wiped(&one, &first.at);

    assert_eq!(
        left_there(&first),
        [
            tisty_core::moved::NAMED,
            "sealed.1/sealed.mark",
            "sealed/sealed.mark"
        ]
    );
}

fn left_there(dav: &Dav) -> Vec<String> {
    dav.stored().into_keys().collect()
}

#[test]
fn a_cloud_left_before_its_key_changed_is_emptied_with_that_key_and_born_again_with_the_next() {
    let (first, second) = (Dav::serving(), Dav::serving());
    let one = left_before_its_key_changed(&first, &second);
    let in_use = second.stored();

    wiped(&one, &first.at);

    assert_eq!(
        left_there(&first),
        [tisty_core::moved::NAMED, "sealed/sealed.mark"]
    );
    assert_eq!(second.stored(), in_use);

    a_round(&one);
    moved(&one, &toward_cloud(&first.at));
    a_round(&one);

    let word = String::from_utf8(first.stored()[tisty_carrier::NAMED].clone()).unwrap();
    assert!(
        word.contains(&format!("sealed = \"{}.1\"", store_of(&one))),
        "{word}"
    );
    let with_the_key_before: Vec<_> = left_there(&first)
        .into_iter()
        .filter(|name| name.starts_with("sealed/") && name != "sealed/sealed.mark")
        .collect();
    assert!(with_the_key_before.is_empty(), "{with_the_key_before:?}");
    assert!(in_the_clear(&first).is_empty());
}

fn opening(one: &Mutex<Session>, at: &CloudAt) -> Result<Opening, &'static str> {
    crate::keying::opening_left(one, at).map_err(|refused| refused.code)
}

#[test]
fn a_cloud_left_before_its_key_changed_is_not_gone_back_to_until_it_is_emptied() {
    let (first, second) = (Dav::serving(), Dav::serving());
    let one = left_before_its_key_changed(&first, &second);
    let before = first.stored();
    let chosen = || not_from_before(&one, &first.at).map_err(|refused| refused.code);

    assert_eq!(
        refusal(&one, &toward_cloud(&first.at)),
        Some("moveToKeyBefore")
    );
    assert_eq!(chosen(), Err("moveToKeyBefore"));
    assert_eq!(first.stored(), before);

    for name in before.keys() {
        first.gone(name);
    }

    assert_eq!(chosen(), Ok(()));
    moved(&one, &toward_cloud(&first.at));
    a_round(&one);
    sealed_at_turn(&first, &store_of(&one), 1);
}

#[test]
fn a_cloud_in_use_is_never_held_to_the_key_it_had_before() {
    let dav = Dav::serving();
    let one = sealed_machine(7);
    filled(&one);
    moved(&one, &toward_cloud(&dav.at));
    a_round(&one);
    log_turned(&one, 7, 1);

    assert!(not_from_before(&one, &dav.at).is_ok());
}

#[test]
fn the_key_before_is_made_only_by_the_phrase_the_log_names_and_nothing_goes_without_it() {
    let (first, second) = (Dav::serving(), Dav::serving());
    let one = left_before_its_key_changed(&first, &second);
    let before = first.stored();

    phrase_gone(&one);
    assert_eq!(opening(&one, &first.at).err(), Some("wipeNeedsPhrase"));

    let another =
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(seed(8).to_bytes().as_ref());
    seed_secrets(&seed_scope(&one))
        .unwrap()
        .write("seed", &another)
        .unwrap();
    assert_eq!(opening(&one, &first.at).err(), Some("cloudOtherPhrase"));
    assert_eq!(first.stored(), before);
}

#[test]
fn a_cloud_opened_with_the_key_before_takes_a_word_and_never_a_copy_nor_a_mark() {
    let (first, second) = (Dav::serving(), Dav::serving());
    let one = left_before_its_key_changed(&first, &second);
    let how = opening(&one, &first.at).ok().unwrap();
    assert!(matches!(how, Opening::Outdated(_)));
    assert!(how.keyed().is_none(), "it is never the key in use");
    let there = || held(&one).reach.apart(&first.at, &how).unwrap();
    let before = left_there(&first);

    there().leave_word("moved on").unwrap();
    assert_eq!(first.stored()[tisty_core::moved::NAMED], b"moved on");

    wrote(&one, "after the key changed");
    let here = held(&one).here();
    let alive = held(&one).alive();
    let _ = tisty_carrier::shift(None, Some(&*there()), &here, &alive, &mut |_| {});
    assert_eq!(left_there(&first), before);

    first.gone("sealed/sealed.mark");
    let mut session = held(&one);
    std::fs::remove_dir_all(session.reach.home_of(&first.at)).unwrap();
    session.reload().unwrap();
    drop(session);
    assert!(there().leave_word("moved on again").is_err());
    assert!(!left_there(&first).contains(&"sealed/sealed.mark".to_string()));
}

#[test]
fn a_provider_showing_a_cloud_left_as_it_was_before_its_key_changed_gets_nothing_deleted() {
    let dav = Dav::serving();
    let one = sealed_machine(7);
    filled(&one);
    moved(&one, &toward_cloud(&dav.at));
    a_round(&one);
    let as_it_was = dav.stored();
    moved(&one, &Toward::Alone);
    wiped(&one, &dav.at);
    log_turned(&one, 7, 1);
    moved(&one, &toward_cloud(&dav.at));
    a_round(&one);
    moved(&one, &Toward::Alone);
    for name in left_there(&dav) {
        dav.gone(&name);
    }
    for (name, body) in &as_it_was {
        dav.put(name, body);
    }
    let shown = dav.stored();

    let refused = opening(&one, &dav.at).err();

    assert_eq!(refused, Some("cloudSealed"));
    assert_eq!(dav.stored(), shown);
}

fn stopped_by_a_word(one: &Mutex<Session>, at: &CloudAt) -> Option<&'static str> {
    let (carrier, data, me) = {
        let session = held(one);
        (
            session.carrying().unwrap(),
            session.paths.data().to_path_buf(),
            session.config.device_id.clone(),
        )
    };
    let place = moved::place_of(&Sync::cloud(at.clone()));
    crate::leaving::heeded(carrier.word_left().as_deref(), &data, &me, &place).map(|one| one.code)
}

fn has_a_word(dav: &Dav) -> bool {
    left_there(dav).contains(&tisty_core::moved::NAMED.to_string())
}

// Two computers in one cloud, the last to leave it being the second, and the first empties it.
fn all_left_and_emptied(dav: &Dav, folder: &Toward) -> (Machine, Machine) {
    let (one, two) = both_in(dav);
    for each in [&one, &two] {
        moved(each, folder);
    }
    wiped(&one, &dav.at);
    a_round(&one);
    assert!(has_a_word(dav));
    (one, two)
}

fn both_in(dav: &Dav) -> (Machine, Machine) {
    let (one, two) = (sealed_machine(7), machine());
    of_one_store(&one, &two);
    phrase(&two, 7);
    log_sealed(&two, 7);
    vouches_for(&one, &two);
    vouches_for(&two, &one);
    filled(&one);
    for each in [&one, &two] {
        moved(each, &toward_cloud(&dav.at));
        a_round(each);
    }
    a_round(&one);
    (one, two)
}

fn toward_folder(room: &tempfile::TempDir) -> Toward {
    Toward::Folder {
        at: room.path().display().to_string(),
    }
}

#[test]
fn a_cloud_all_left_and_one_emptied_is_come_back_to_without_the_word_of_the_others_in_the_way() {
    let (dav, room) = (Dav::serving(), tempfile::tempdir().unwrap());
    let (one, _two) = all_left_and_emptied(&dav, &toward_folder(&room));

    moved_but(&one, &toward_cloud(&dav.at), || {
        assert!(has_a_word(&dav), "it goes only once the move ends");
    });

    assert_eq!(stopped_by_a_word(&one, &dav.at), None);
    assert!(!has_a_word(&dav));
    a_round(&one);
}

fn chosen(one: &Mutex<Session>, at: &CloudAt) {
    let alone = crate::OneAtATime::idle();
    crate::answers::clouding::chosen_now(one, &alone, at.clone()).unwrap();
}

#[test]
fn a_cloud_emptied_once_all_had_left_is_turned_on_again_without_the_word_of_the_others_in_the_way()
{
    let (dav, room) = (Dav::serving(), tempfile::tempdir().unwrap());
    let (one, _two) = all_left_and_emptied(&dav, &toward_folder(&room));
    moved(&one, &Toward::Alone);

    chosen(&one, &dav.at);

    assert_eq!(stopped_by_a_word(&one, &dav.at), None);
    assert!(!has_a_word(&dav));
    a_round(&one);
    all_sealed(&dav);
}

#[test]
fn a_cloud_turned_on_with_anything_beside_the_word_of_the_others_keeps_that_word() {
    let (dav, room) = (Dav::serving(), tempfile::tempdir().unwrap());
    let (one, _two) = all_left_and_emptied(&dav, &toward_folder(&room));
    moved(&one, &Toward::Alone);
    dav.put("notas.txt", b"a list");

    chosen(&one, &dav.at);

    assert!(has_a_word(&dav));
    assert!(stopped_by_a_word(&one, &dav.at).is_some());
}

#[test]
fn a_move_back_cut_halfway_leaves_the_word_and_takes_it_away_once_it_goes_on_and_ends() {
    let (dav, room) = (Dav::serving(), tempfile::tempdir().unwrap());
    let (one, _two) = all_left_and_emptied(&dav, &toward_folder(&room));
    let word = dav.stored()[tisty_core::moved::NAMED].clone();
    let end = ends(&one, &toward_cloud(&dav.at)).ok().unwrap();
    assert_eq!(halfway(&end, None, end.to.clone()), Ok(Shift::Ready));
    drop(end);
    assert_eq!(dav.stored()[tisty_core::moved::NAMED], word);
    a_round(&one);

    moved(&one, &toward_cloud(&dav.at));

    assert!(!has_a_word(&dav));
    a_round(&one);
}

#[test]
fn a_word_found_beside_anything_else_or_a_later_one_still_stops_whoever_was_never_there() {
    let (dav, room) = (Dav::serving(), tempfile::tempdir().unwrap());
    let (one, _two) = all_left_and_emptied(&dav, &toward_folder(&room));
    let goes = || {
        let end = ends(&one, &toward_cloud(&dav.at)).ok().unwrap();
        end.joins.rejoined
    };

    dav.put("notas.txt", b"a list");
    assert!(!goes(), "something else is there");
    dav.gone("notas.txt");
    assert!(goes());

    dav.put("notas.txt", b"a list");
    assert!(goes(), "the word it found when only that was there");
    dav.put(tisty_core::moved::NAMED, b"a later word");
    assert!(!goes(), "another word was left since");
}

#[test]
fn a_computer_that_never_left_syncs_again_with_whoever_came_back_and_keeps_what_it_had_not_sent() {
    let (dav, room) = (Dav::serving(), tempfile::tempdir().unwrap());
    let (one, two) = both_in(&dav);
    wrote(&two, "never sent");
    moved(&one, &toward_folder(&room));
    assert!(stopped_by_a_word(&two, &dav.at).is_some());
    wiped(&one, &dav.at);
    a_round(&one);
    wrote(&one, "while it was away");
    moved(&one, &toward_cloud(&dav.at));

    assert_eq!(stopped_by_a_word(&two, &dav.at), None);
    a_round(&two);
    a_round(&one);

    let all = ["never sent", "water the plants", "while it was away"];
    assert_eq!(titles(&two), all);
    assert_eq!(titles(&one), all);
    all_sealed(&dav);
}

#[test]
fn a_computer_that_missed_the_change_never_seals_with_the_key_before_where_the_word_is_not_up_yet()
{
    let dav = Dav::serving();
    let one = turned_machine(7, 1);
    filled(&one);
    moved(&one, &toward_cloud(&dav.at));
    a_round(&one);
    let two = machine();
    of_one_store(&one, &two);
    phrase(&two, 7);
    log_turned(&two, 7, 0);
    vouches_for(&two, &one);
    wrote(&two, "written on two");
    dav.gone(tisty_carrier::NAMED);

    let _ = across(&two, &toward_cloud(&dav.at));

    let stored = dav.stored();
    assert!(
        !stored.keys().any(|name| name.starts_with("sealed/store/")),
        "{:?}",
        stored.keys().collect::<Vec<_>>()
    );
}

#[test]
fn a_backup_from_before_the_key_changed_never_has_a_new_cloud_sealed_with_the_key_before() {
    let (first, second) = (Dav::serving(), Dav::serving());
    let one = sealed_machine(7);
    filled(&one);
    let paths = held(&one).paths.clone();
    let backup = tisty_core::backup::before_a_change(&paths, jiff::Timestamp::now()).unwrap();
    log_turned(&one, 7, 1);
    moved(&one, &toward_cloud(&first.at));
    a_round(&one);
    sealed_at_turn(&first, &store_of(&one), 1);
    moved(&one, &Toward::Alone);

    tisty_core::backup::read(&paths, &backup).unwrap();
    *held(&one) = Session::at(paths).unwrap();
    let cloud = store_of(&one);
    let logged = held(&one).state.sealed.get(&cloud).cloned();
    assert_eq!(logged.as_deref().and_then(turn_named), Some(0));
    moved(&one, &toward_cloud(&second.at));

    sealed_at_turn(&second, &cloud, 1);
}

fn at_its_turn(n: u8, turned: u32) -> Machine {
    match turned {
        0 => sealed_machine(n),
        turned => turned_machine(n, turned),
    }
}

#[test]
fn a_cloud_deleted_whole_is_left_whatever_the_turn_of_its_key() {
    for turned in [0, 1] {
        let dav = Dav::serving();
        let one = at_its_turn(7, turned);
        filled(&one);
        moved(&one, &toward_cloud(&dav.at));
        a_round(&one);
        dav.emptied_whole();
        assert_eq!(tried_round(&one).as_deref(), Some("cloud-emptied"));
        let turns = crate::sealing::Turns::default();

        let ready = crate::rekeying::ready_to_leave(&one, &turns, &dav.at);

        let refused = ready.err().map(|why| Refusal::from(why).code);
        assert_eq!(refused, None, "turn {turned}");
        moved_but(&one, &Toward::Alone, || {});
        assert!(
            held(&one)
                .config
                .sync
                .as_ref()
                .is_none_or(|way| tisty_carrier::cloud_of(Some(way)).is_none())
        );
        assert_eq!(titles(&one), ["water the plants"], "turn {turned}");
    }
}

#[test]
fn a_cloud_that_lost_only_its_word_is_not_left_while_something_sealed_is_in_sight() {
    let dav = Dav::serving();
    let one = turned_machine(7, 1);
    filled(&one);
    moved(&one, &toward_cloud(&dav.at));
    a_round(&one);
    dav.gone(tisty_carrier::NAMED);
    let turns = crate::sealing::Turns::default();

    let ready = crate::rekeying::ready_to_leave(&one, &turns, &dav.at);

    assert!(ready.is_err());
}

fn ready_to_rekey(one: &Mutex<Session>, at: &CloudAt) -> Option<&'static str> {
    let session = held(one);
    let home = session.reach.home_of(at);
    crate::rekeying::turning_from(&session, &home)
        .err()
        .map(|refused| refused.code)
}

fn key_changed(one: &Mutex<Session>) {
    let (plain, home, _) = crate::sealing::plain_of(one).unwrap();
    let (now, device) = {
        let session = held(one);
        let device = session.config.device_id.0.clone();
        let now = crate::rekeying::turning_from(&session, &home).ok().unwrap();
        (now, device)
    };
    let seed = Seed::from_bytes(&[7; 32]);
    let keys = [now.turned, now.turned + 1].map(|turned| CloudKey::of_turn(&seed, turned));
    let mut turning =
        tisty_carrier::Turning::rekey(plain, &home, keys.into(), &now.cloud, &device).unwrap();
    let stepped = turning.step().unwrap();
    assert!(
        matches!(stepped, tisty_carrier::Stepped::Copying { done, .. } if done > 0),
        "{stepped:?}"
    );
}

fn plain_kept(one: &Mutex<Session>, at: &CloudAt) -> Option<usize> {
    let home = held(one).reach.home_of(at);
    crate::sealing::plain_kept(&home, &store_of(one))
}

#[test]
fn a_cloud_come_to_sealed_changes_its_key_with_no_plain_copy_to_delete_first() {
    let dav = Dav::serving();
    let one = sealed_machine(7);
    filled(&one);

    moved(&one, &toward_cloud(&dav.at));
    a_round(&one);

    assert_eq!(ready_to_rekey(&one, &dav.at), None);
    key_changed(&one);
}

#[test]
fn a_computer_that_comes_later_to_a_cloud_born_sealed_has_no_plain_copy_to_delete_either() {
    let dav = Dav::serving();
    let (one, two) = both_in(&dav);
    assert_eq!(plain_kept(&two, &dav.at), Some(0));

    let three = machine();
    of_one_store(&two, &three);
    phrase(&three, 7);
    log_sealed(&three, 7);
    vouches_for(&three, &one);
    vouches_for(&three, &two);
    chosen(&three, &dav.at);
    a_round(&three);
    assert_eq!(plain_kept(&three, &dav.at), Some(0));
}

#[test]
fn something_of_tisty_in_the_clear_beside_a_cloud_come_to_still_has_to_be_deleted_first() {
    for name in ["docs/dev_b-0001.md", "store/dev_b/active.tisty"] {
        let dav = Dav::serving();
        let one = sealed_machine(7);
        filled(&one);
        moved_but(&one, &toward_cloud(&dav.at), || {
            dav.put(name, b"in the clear")
        });

        assert_eq!(
            ready_to_rekey(&one, &dav.at),
            Some("sealingPlainFirst"),
            "{name}"
        );
        assert!(dav.stored().contains_key(name));
    }
}

#[test]
fn a_cloud_that_could_not_be_listed_as_a_move_ended_still_asks_for_the_plain_copy_to_be_deleted() {
    let dav = Dav::serving();
    let one = sealed_machine(7);
    filled(&one);
    moved_but(&one, &toward_cloud(&dav.at), || dav.down(true));
    dav.down(false);
    a_round(&one);

    assert_eq!(ready_to_rekey(&one, &dav.at), Some("sealingPlainFirst"));
}

#[test]
fn a_cloud_emptied_and_come_back_to_has_no_plain_copy_to_delete_whichever_way() {
    for by_a_move in [true, false] {
        let (dav, room) = (Dav::serving(), tempfile::tempdir().unwrap());
        let (one, _two) = all_left_and_emptied(&dav, &toward_folder(&room));
        match by_a_move {
            true => moved(&one, &toward_cloud(&dav.at)),
            false => {
                moved(&one, &Toward::Alone);
                chosen(&one, &dav.at);
            }
        }
        a_round(&one);

        assert_eq!(plain_kept(&one, &dav.at), Some(0), "a move: {by_a_move}");
    }
}
