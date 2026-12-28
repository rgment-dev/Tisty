use super::*;
use crate::Shift;
use crate::cloud::tests::cutting::{Cutting, Did, Goes};

const MARK_AT: &str = "sealed/sealed.mark";

// The first mark is there after every write, and a place at rest always names its cloud.
fn watching(fake: &Arc<Fake>) -> Arc<Cutting> {
    let look = |fake: &Fake, _: Did<'_>| {
        let said = word(fake);
        assert!(
            !said.contains("rekey:resting") || tisty_sync::sealed_in(&said).is_some(),
            "resting with nothing sealed: {said}"
        );
        assert_eq!(fake.copies_of(MARK_AT), 1, "the first mark went: {said}");
    };
    Cutting::watched_by(fake, Arc::new(look))
}

fn keyed(turned: u32) -> CloudKey {
    CloudKey::of_turn(&Seed::from_bytes(&[7; 32]), turned)
}

fn rekeying(
    remote: Arc<dyn Remote>,
    setting: &Setting,
    device: &str,
    from: u32,
) -> Result<Turning, Hitch> {
    Turning::rekey(
        remote,
        &home_of(setting, device),
        (keyed(from), keyed(from + 1)),
        CLOUD,
        device,
    )
}

pub(super) fn rekeyed(setting: &Setting, fake: &Arc<Fake>, from: u32) {
    to_the_end(&mut rekeying(fake.clone(), setting, "dev_a", from).unwrap());
}

fn switched_over(setting: &Setting, fake: &Arc<Fake>) -> Turning {
    let mut turning = rekeying(fake.clone(), setting, "dev_a", 0).unwrap();
    for _ in 0..200 {
        if turning.step().unwrap() == Stepped::Switched {
            return turning;
        }
    }
    panic!("the place never switched");
}

pub(super) fn reading_at(
    setting: &Setting,
    fake: &Arc<Fake>,
    device: &str,
    from: &Desk,
    turned: u32,
) -> Desk {
    let base = desk(setting, device);
    let sealed: Arc<dyn Remote> = Arc::new(crate::Sealed::new(fake.clone(), keyed(turned), CLOUD));
    let reader = Desk {
        here: base.here,
        carrier: Arc::new(Cloud::over(sealed, home_of(setting, device))),
    };
    reader.vouches_for(from);
    from.vouches_for(&reader);
    reader
}

fn names_under(fake: &Fake, folder: &str) -> Vec<String> {
    fake.list(folder)
        .unwrap()
        .into_iter()
        .map(|one| one.name)
        .collect()
}

fn body(fake: &Fake, name: &str) -> Vec<u8> {
    let mut said = Vec::new();
    fake.fetch(name, 0, &mut said).unwrap();
    said
}

// Everything under the folder of `turned` opens with its key and with none before it.
fn opens_only_with(fake: &Arc<Fake>, turned: u32) {
    let folder = format!("sealed.{turned}");
    let theirs = crate::Sealed::new(fake.clone(), keyed(turned), CLOUD);
    let before = crate::Sealed::at_turn(fake.clone(), keyed(turned - 1), CLOUD, turned);
    let mut seen = 0;
    for name in names_under(fake, &folder) {
        let inside = name.strip_prefix(&format!("{folder}/")).unwrap();
        if inside == "sealed.mark" {
            continue;
        }
        theirs
            .fetch(inside, 0, &mut Vec::new())
            .unwrap_or_else(|e| panic!("{name} does not open with its key: {e:?}"));
        assert!(
            before.fetch(inside, 0, &mut Vec::new()).is_err(),
            "{name} opens with the key before"
        );
        seen += 1;
    }
    assert!(seen > 0, "nothing was sealed under {folder}");
}

fn only_the_turned_mark_stays(fake: &Fake) {
    assert_eq!(names_under(fake, "sealed"), [MARK_AT.to_string()]);
    assert_eq!(body(fake, MARK_AT), tisty_share_proto::cloud::mark_turned());
}

#[test]
fn a_rekey_seals_everything_again_under_the_next_key_and_leaves_only_the_old_mark() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);

    let held = crate::rekey_size(&*fake, 0).unwrap();

    rekeyed(&setting, &fake, 0);

    assert!(held > 0 && crate::rekey_size(&*fake, 1).unwrap() >= held - 512);
    assert_eq!(crate::key_turn(&home_of(&setting, "dev_a"), CLOUD), 1);
    assert_eq!(
        tisty_sync::sealing_in(&word(&fake)),
        tisty_sync::Sealing::Sealed(tisty_sync::SealedAs::of("store_one", 1))
    );
    only_the_turned_mark_stays(&fake);
    opens_only_with(&fake, 1);
    let two = reading_at(&setting, &fake, "dev_b", &one, 1);
    two.round(Way::Both);
    assert_eq!(two.titles(), ["antes de cifrar"]);
    assert_eq!(two.doc(DOC).as_deref(), Some("# Plan\n\nantes de cifrar\n"));
}

#[test]
fn a_machine_on_the_old_key_reads_and_writes_while_the_copy_goes_and_nothing_is_lost() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    let two = reading_at(&setting, &fake, "dev_b", &one, 0);
    two.round(Way::Both);
    let mut turning = rekeying(fake.clone(), &setting, "dev_a", 0).unwrap();
    let mut written = vec!["antes de cifrar".to_string()];
    for at in 0..200 {
        match turning.step().unwrap() {
            Stepped::Copying { .. } => {
                let title = format!("durante la copia {at:03}");
                two.wrote(&title);
                two.round(Way::Both);
                written.push(title);
            }
            _ => break,
        }
    }
    assert!(written.len() > 1, "nothing was written during the copy");

    to_the_end(&mut turning);

    written.sort();
    let three = reading_at(&setting, &fake, "dev_c", &one, 1);
    three.vouches_for(&two);
    three.round(Way::Both);
    assert_eq!(three.titles(), written);
}

fn unsealed_there(fake: &Fake) -> Vec<(String, Vec<u8>)> {
    let mut all: Vec<_> = names_under(fake, "")
        .into_iter()
        .filter(|name| !name.starts_with("sealed") && name != tisty_sync::NAMED)
        .map(|name| (name.clone(), body(fake, &name)))
        .collect();
    all.sort();
    all
}

#[test]
fn what_stays_unencrypted_is_never_touched_by_a_rekey_nor_by_giving_it_up_nor_by_ending_it() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let before = unsealed_there(&fake);
    assert!(
        before.iter().any(|(name, _)| *name == doc_name()),
        "{before:?}"
    );

    let mut turning = rekeying(fake.clone(), &setting, "dev_a", 0).unwrap();
    turning.step().unwrap();
    assert!(turning.abort(|| Ok(())).unwrap());
    assert_eq!(unsealed_there(&fake), before, "giving it up");

    rekeyed(&setting, &fake, 0);
    assert_eq!(unsealed_there(&fake), before, "the change");

    let home = home_of(&setting, "dev_b");
    std::fs::create_dir_all(&home).unwrap();
    crate::finish_rekey(fake.clone(), &home, &keyed(1), CLOUD, true).unwrap();
    assert_eq!(unsealed_there(&fake), before, "ending it");
}

#[test]
fn giving_up_a_rekey_leaves_the_old_copy_whole_and_takes_the_new_away() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    let before = names_under(&fake, "sealed");
    let mut turning = rekeying(fake.clone(), &setting, "dev_a", 0).unwrap();
    turning.step().unwrap();
    assert!(!names_under(&fake, "sealed.1").is_empty());

    assert!(turning.abort(|| Ok(())).unwrap());

    assert_eq!(
        tisty_sync::sealing_in(&word(&fake)),
        tisty_sync::Sealing::Sealed(tisty_sync::SealedAs::of(CLOUD, 0))
    );
    assert!(!word(&fake).contains("sealing"), "{}", word(&fake));
    assert!(names_under(&fake, "sealed.1").is_empty());
    assert_eq!(names_under(&fake, "sealed"), before);
    let two = reading_at(&setting, &fake, "dev_b", &one, 0);
    two.round(Way::Both);
    assert_eq!(two.titles(), ["antes de cifrar"]);
}

#[test]
fn a_rekey_another_machine_abandoned_is_given_up_by_one_holding_only_the_old_key() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    let before = names_under(&fake, "sealed");
    let mut theirs = rekeying(fake.clone(), &setting, "dev_a", 0).unwrap();
    theirs.step().unwrap();

    let given = Turning::orphaned(
        fake.clone(),
        &home_of(&setting, "dev_b"),
        keyed(0),
        CLOUD,
        0,
        |_| Ok(()),
    );

    assert_eq!(given.unwrap(), Some(Turn::Rekey));
    assert_eq!(
        tisty_sync::sealing_in(&word(&fake)),
        tisty_sync::Sealing::Sealed(tisty_sync::SealedAs::of(CLOUD, 0))
    );
    assert!(
        names_under(&fake, "sealed.1").is_empty(),
        "{:?}",
        names_under(&fake, "sealed.1")
    );
    assert_eq!(names_under(&fake, "sealed"), before);
    let two = reading_at(&setting, &fake, "dev_b", &one, 0);
    two.round(Way::Both);
    assert_eq!(two.titles(), ["antes de cifrar"]);
}

// Takes the turn up as the app would, from the journal or else from the start, until it says it is done.
fn driven(
    remote: &Arc<Cutting>,
    setting: &Setting,
    held: Option<Turning>,
    begin: impl Fn() -> Result<Turning, Hitch>,
    keys: (u32, u32),
    cut: usize,
) {
    let home = home_of(setting, "dev_a");
    let mut turning = held.or_else(|| begin().ok());
    for _ in 0..300 {
        let resumed = || {
            let left = Turning::left(&home)?;
            match left.turn == Turn::Rekey && !left.switched {
                true => {
                    Turning::resume_rekey(remote.clone(), &home, (keyed(keys.0), keyed(keys.1)))
                }
                false => Turning::resume(remote.clone(), &home, keyed(keys.1)),
            }
        };
        let Some(mut now) = turning.take().or_else(resumed).or_else(|| begin().ok()) else {
            continue;
        };
        match now.step() {
            Ok(Stepped::Done) => return,
            Ok(Stepped::GaveUp) => panic!("cut {cut}: gave up on its own"),
            Ok(_) => turning = Some(now),
            Err(_) => {}
        }
    }
    panic!("cut {cut}: never ended");
}

#[test]
fn a_rekey_cut_at_any_call_is_taken_up_again_and_loses_nothing() {
    let calls = {
        let (setting, fake) = drive();
        sealed_on(&setting, &fake);
        let remote = watching(&fake);
        to_the_end(&mut rekeying(remote.clone(), &setting, "dev_a", 0).unwrap());
        remote.calls()
    };
    assert!(calls > 0);
    for cut in 0..calls {
        let (setting, fake) = drive();
        let one = sealed_on(&setting, &fake);
        let remote = watching(&fake);
        remote.cut_after(cut);

        driven(
            &remote,
            &setting,
            None,
            || rekeying(remote.clone(), &setting, "dev_a", 0),
            (0, 1),
            cut,
        );

        assert_eq!(
            tisty_sync::sealing_in(&word(&fake)),
            tisty_sync::Sealing::Sealed(tisty_sync::SealedAs::of("store_one", 1)),
            "cut {cut}"
        );
        only_the_turned_mark_stays(&fake);
        opens_only_with(&fake, 1);
        let two = reading_at(&setting, &fake, "dev_b", &one, 1);
        two.round(Way::Both);
        assert_eq!(two.titles(), ["antes de cifrar"], "cut {cut}");
        assert_eq!(
            two.doc(DOC).as_deref(),
            Some("# Plan\n\nantes de cifrar\n"),
            "cut {cut}"
        );
    }
}

#[test]
fn a_wipe_with_the_key_before_is_refused_with_nothing_written() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    rekeyed(&setting, &fake, 0);
    let revision = || fake.about(tisty_sync::NAMED).unwrap().unwrap().revision;
    let (before, there) = (revision(), names_under(&fake, ""));

    let wiped = crate::wipe_behind(fake.clone(), &home_of(&setting, "dev_a"), key(), CLOUD);

    assert!(wiped.is_err(), "{wiped:?}");
    assert_eq!((revision(), names_under(&fake, "")), (before, there));
}

fn finishing(
    remote: Arc<dyn Remote>,
    setting: &Setting,
    device: &str,
    asked: bool,
) -> Result<crate::Wiped, Hitch> {
    crate::finish_rekey(remote, &home_of(setting, device), &keyed(1), CLOUD, asked)
}

fn stands(setting: &Setting, fake: &Arc<Fake>) -> bool {
    crate::stands(&**fake, &home_of(setting, "dev_b"), &keyed(1), CLOUD).unwrap()
}

#[test]
fn before_the_switch_the_new_key_does_not_stand_and_nothing_is_finished() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    assert!(!stands(&setting, &fake));
    assert!(finishing(fake.clone(), &setting, "dev_b", false).is_err());
    let mut turning = rekeying(fake.clone(), &setting, "dev_a", 0).unwrap();
    turning.step().unwrap();
    let there = names_under(&fake, "");

    assert!(!stands(&setting, &fake));
    assert!(finishing(fake.clone(), &setting, "dev_b", true).is_err());

    assert_eq!(names_under(&fake, ""), there);
}

#[test]
fn a_cut_right_after_the_switch_still_names_the_key_and_wipes() {
    let calls = {
        let (setting, fake) = drive();
        sealed_on(&setting, &fake);
        drop(switched_over(&setting, &fake));
        let remote = watching(&fake);
        finishing(remote.clone(), &setting, "dev_b", true).unwrap();
        remote.calls()
    };
    assert!(calls > 0);
    for cut in 0..calls {
        let (setting, fake) = drive();
        let one = sealed_on(&setting, &fake);
        drop(switched_over(&setting, &fake));
        assert!(stands(&setting, &fake), "cut {cut}");
        assert!(names_under(&fake, "sealed").len() > 1, "cut {cut}");
        let remote = watching(&fake);
        remote.cut_after(cut);

        let _ = finishing(remote.clone(), &setting, "dev_b", true);
        let wiped = finishing(remote.clone(), &setting, "dev_b", true).unwrap();
        let again = finishing(remote, &setting, "dev_b", false).unwrap();

        assert_eq!((wiped.left, again.left, again.gone), (0, 0, 0), "cut {cut}");
        only_the_turned_mark_stays(&fake);
        let two = reading_at(&setting, &fake, "dev_c", &one, 1);
        two.round(Way::Both);
        assert_eq!(two.titles(), ["antes de cifrar"], "cut {cut}");
    }
}

#[test]
fn a_machine_that_did_not_copy_takes_nothing_of_the_old_copy_until_the_person_asks() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    drop(switched_over(&setting, &fake));
    let there = names_under(&fake, "sealed");
    let files = there.len() - 1;

    let wiped = finishing(fake.clone(), &setting, "dev_b", false).unwrap();

    assert_eq!((wiped.gone, wiped.left), (0, files));
    assert_eq!(names_under(&fake, "sealed"), there);
    let asked = finishing(fake.clone(), &setting, "dev_b", true).unwrap();
    assert_eq!((asked.gone, asked.left), (files, 0));
    only_the_turned_mark_stays(&fake);
}

#[test]
fn giving_up_after_the_switch_says_so_and_undoes_nothing() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let turning = switched_over(&setting, &fake);
    let said = word(&fake);
    let there = names_under(&fake, "");

    assert!(!turning.abort(|| panic!("nothing is undone")).unwrap());

    assert_eq!(word(&fake), said);
    assert_eq!(names_under(&fake, ""), there);
}

// The provider shows the place as it was: the old word and the old folder, its first mark with them.
fn shown_as_it_was(fake: &Arc<Fake>, rekey: impl FnOnce()) {
    let was: Vec<(String, Vec<u8>)> = names_under(fake, "sealed")
        .into_iter()
        .chain([tisty_sync::NAMED.to_string()])
        .map(|name| {
            let said = body(fake, &name);
            (name, said)
        })
        .collect();
    rekey();
    let dir = tempfile::tempdir().unwrap();
    for (at, (name, said)) in was.into_iter().enumerate() {
        let held = dir.path().join(at.to_string());
        std::fs::write(&held, said).unwrap();
        fake.put(&name, &held, Expect::Any).unwrap();
    }
}

#[test]
fn a_place_that_names_an_older_key_than_this_machine_used_is_refused() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    shown_as_it_was(&fake, || {
        rekeyed(&setting, &fake, 0);
        let two = reading_at(&setting, &fake, "dev_b", &one, 1);
        two.round(Way::Both);
    });
    let writes = fake.uploaded().len();

    for device in ["dev_a", "dev_b"] {
        let back = reading_at(&setting, &fake, device, &one, 0);
        back.wrote("con la llave de antes");

        let refused = back.carry(Way::Both, Holds::Everywhere).err();

        assert!(
            matches!(refused, Some(Trouble::Sealed(_))),
            "{device}: {refused:?}"
        );
        assert_eq!(fake.uploaded().len(), writes, "{device} wrote");
    }
}

#[test]
fn without_the_mirror_folder_the_log_s_name_for_the_new_key_keeps_the_old_one_out() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    shown_as_it_was(&fake, || rekeyed(&setting, &fake, 0));
    std::fs::remove_dir_all(home_of(&setting, "dev_a")).unwrap();
    let named = |turned: u32| keyed(turned).named_for(CLOUD);
    let opened = |key: u32, name: u32| {
        crate::Sealed::opened(fake.clone(), keyed(key), CLOUD, &named(name)).is_some()
    };

    assert!(!opened(0, 1));
    assert!(opened(0, 0), "the control: a log that names the first key");
    assert!(opened(1, 1), "the control: the key the log names");
}

#[test]
fn a_known_limit_with_no_mirror_folder_and_no_log_heard_the_phrase_opens_the_old_copy() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    shown_as_it_was(&fake, || rekeyed(&setting, &fake, 0));
    std::fs::remove_dir_all(home_of(&setting, "dev_a")).unwrap();

    let back = reading_at(&setting, &fake, "dev_a", &one, 0);
    back.wrote("con la llave de antes");

    assert!(back.carry(Way::Both, Holds::Everywhere).is_ok());
}

#[test]
fn a_cloud_whose_key_was_turned_is_never_taken_back_to_the_clear_and_nothing_is_touched() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    rekeyed(&setting, &fake, 0);
    let there = fake.list("").unwrap();
    for (device, turned) in [("dev_a", 1), ("dev_b", 1), ("dev_b", 0)] {
        let home = home_of(&setting, device);

        let refused = Turning::begin(fake.clone(), &home, keyed(turned), CLOUD, device, Turn::Off);

        assert!(
            matches!(refused, Err(Hitch::Barred(Trouble::Refused(_)))),
            "{device} with key {turned}"
        );
        assert_eq!(fake.list("").unwrap(), there, "{device} with key {turned}");
        assert_eq!(Turning::left(&home), None);
    }
}

fn sealing_again(remote: &Arc<Cutting>, setting: &Setting) -> Result<Turning, Hitch> {
    let home = home_of(setting, "dev_a");
    let turned = crate::turn_to_seal(&**remote, &home, CLOUD)?;
    Turning::begin(
        remote.clone(),
        &home,
        keyed(turned),
        CLOUD,
        "dev_a",
        Turn::On,
    )
}

// Its key turned, everyone left, it was emptied, and one machine comes back to it with nothing of it on its disk.
fn emptied_and_back(setting: &Setting, fake: &Arc<Fake>) -> Desk {
    emptied_once_cleaned_up(setting, fake);
    fake.delete(tisty_core::moved::NAMED, None).unwrap();
    std::fs::remove_dir_all(home_of(setting, "dev_a")).unwrap();
    let back = desk(setting, "dev_a");
    back.round(Way::Both);
    back
}

#[test]
fn sealing_an_emptied_cloud_again_survives_a_cut_at_any_call_and_never_goes_back_a_key() {
    let calls = {
        let (setting, fake) = drive();
        emptied_and_back(&setting, &fake);
        let remote = watching(&fake);
        let begin = || sealing_again(&remote, &setting);
        driven(&remote, &setting, None, begin, (0, 1), 0);
        remote.calls()
    };
    assert!(calls > 0);
    for cut in 0..calls {
        let (setting, fake) = drive();
        let one = emptied_and_back(&setting, &fake);
        let remote = watching(&fake);
        remote.cut_after(cut);

        let begin = || sealing_again(&remote, &setting);
        driven(&remote, &setting, None, begin, (0, 1), cut);

        assert_eq!(
            tisty_sync::sealing_in(&word(&fake)),
            tisty_sync::Sealing::Sealed(tisty_sync::SealedAs::of("store_one", 1)),
            "cut {cut}"
        );
        let two = reading_at(&setting, &fake, "dev_d", &one, 1);
        two.round(Way::Both);
        assert_eq!(two.titles(), ["antes de cifrar"], "cut {cut}");
    }
}

fn moved_away(from: &Desk, to: Option<&dyn Carrier>) -> Shift {
    crate::shift(Some(&*from.carrier), to, &from.here, &[], &mut |_| {}).unwrap()
}

#[test]
fn whoever_wants_it_in_the_clear_moves_from_a_turned_cloud_to_another_place_with_everything() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    let home = home_of(&setting, "dev_a");
    crate::wipe_behind(fake.clone(), &home, key(), CLOUD).unwrap();
    rekeyed(&setting, &fake, 0);
    let late = reading_at(&setting, &fake, "dev_c", &one, 1);
    late.round(Way::Both);
    late.wrote("escrito tras el cambio");
    late.round(Way::Both);
    let two = reading_at(&setting, &fake, "dev_b", &one, 1);
    two.vouches_for(&late);
    let (elsewhere, clear) = drive();

    let there = desk(&elsewhere, "dev_b");
    assert_eq!(
        moved_away(&two, Some(&*there.carrier)),
        Shift::Ready,
        "brought home and sent on"
    );
    assert!(crate::all_home(&*two.carrier, &two.here, &[]).unwrap());
    two.carrier.leave_word("{}").unwrap();
    two.carrier.wipe().unwrap();

    let left: Vec<String> = names_under(&fake, "")
        .into_iter()
        .filter(|name| !crate::marks::is_one(name))
        .collect();
    assert_eq!(left, [tisty_core::moved::NAMED]);
    assert!(two.carrier.only_word_left());
    assert!(
        !names_under(&clear, "store").is_empty()
            && !names_under(&clear, "")
                .iter()
                .any(|name| crate::sealed::is_folder(name.split('/').next().unwrap())),
        "in the clear over there"
    );
    let titles = ["antes de cifrar", "escrito tras el cambio"];
    assert_eq!(two.titles(), titles);
    let three = desk(&elsewhere, "dev_e");
    for writer in [&one, &two, &late] {
        three.vouches_for(writer);
    }
    three.round(Way::Both);
    assert_eq!(three.titles(), titles);
}

// Gives up as the app would: again and again from the journal until none is left.
fn given_up(remote: &Arc<Cutting>, setting: &Setting, turning: Turning, keys: (u32, u32)) {
    let home = home_of(setting, "dev_a");
    let mut held = Some(turning);
    for _ in 0..50 {
        let resumed = || match Turning::left(&home)?.turn {
            Turn::Rekey => {
                Turning::resume_rekey(remote.clone(), &home, (keyed(keys.0), keyed(keys.1)))
                    .or_else(|| Turning::resume(remote.clone(), &home, keyed(keys.1)))
            }
            _ => Turning::resume(remote.clone(), &home, keyed(keys.1)),
        };
        let Some(now) = held.take().or_else(resumed) else {
            assert_eq!(Turning::left(&home), None, "a journal nothing takes up");
            return;
        };
        let _ = now.abort(|| Ok(()));
    }
    panic!("never given up");
}

#[test]
fn giving_up_turns_of_a_turned_key_at_any_cut_leaves_the_cloud_sealed_as_it_was() {
    #[derive(Debug, Clone, Copy)]
    enum Given {
        On,
        Rekey,
    }
    for given in [Given::On, Given::Rekey] {
        let begun = |cut: Option<usize>| {
            let (setting, fake) = drive();
            match given {
                Given::On => drop(emptied_and_back(&setting, &fake)),
                Given::Rekey => {
                    sealed_on(&setting, &fake);
                    rekeyed(&setting, &fake, 0);
                }
            }
            let remote = watching(&fake);
            let before = tisty_sync::sealing_in(&word(&fake));
            let mut turning = match given {
                Given::On => sealing_again(&remote, &setting),
                Given::Rekey => rekeying(remote.clone(), &setting, "dev_a", 1),
            }
            .unwrap();
            turning.step().unwrap();
            let so_far = remote.calls();
            if let Some(cut) = cut {
                remote.cut_after(cut);
            }
            let keys = match given {
                Given::Rekey => (1, 2),
                _ => (0, 1),
            };
            given_up(&remote, &setting, turning, keys);
            (fake, before, remote.calls() - so_far)
        };
        let calls = begun(None).2;
        assert!(calls > 0);
        for cut in 0..calls {
            let (fake, before, _) = begun(Some(cut));

            let said = word(&fake);
            assert_eq!(
                tisty_sync::sealing_in(&said),
                before,
                "{given:?} cut {cut}: {said}"
            );
        }
    }
}

#[test]
fn a_rekey_begins_only_from_the_key_that_seals_to_the_very_next_one() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let said = word(&fake);
    let there = names_under(&fake, "");
    let home = home_of(&setting, "dev_a");
    let other = |turned| CloudKey::of_turn(&Seed::from_bytes(&[8; 32]), turned);
    let rekey = |keys| Turning::rekey(fake.clone(), &home, keys, CLOUD, "dev_a");

    let refused = [
        (
            "without the key before",
            Turning::begin(fake.clone(), &home, keyed(1), CLOUD, "dev_a", Turn::Rekey),
        ),
        ("two turns ahead", rekey((keyed(0), keyed(2)))),
        ("the same turn", rekey((keyed(0), keyed(0)))),
        ("another phrase", rekey((other(0), other(1)))),
    ];

    for (why, result) in refused {
        assert!(matches!(result, Err(Hitch::Barred(_))), "{why}");
    }
    assert_eq!(word(&fake), said);
    assert_eq!(names_under(&fake, ""), there);
    assert_eq!(Turning::left(&home), None);
}

#[test]
fn a_cloud_in_the_clear_is_never_rekeyed() {
    let (setting, fake) = drive();
    written(&setting);
    let said = word(&fake);

    let refused = rekeying(fake.clone(), &setting, "dev_a", 0);

    assert!(matches!(refused, Err(Hitch::Barred(Trouble::Unsealed(_)))));
    assert_eq!(word(&fake), said);
    assert!(names_under(&fake, "sealed.1").is_empty());
}

#[test]
fn a_second_rekey_takes_the_cloud_on_to_the_third_key() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    rekeyed(&setting, &fake, 0);

    rekeyed(&setting, &fake, 1);

    assert_eq!(
        tisty_sync::sealing_in(&word(&fake)),
        tisty_sync::Sealing::Sealed(tisty_sync::SealedAs::of("store_one", 2))
    );
    opens_only_with(&fake, 2);
    only_the_turned_mark_stays(&fake);
    assert_eq!(names_under(&fake, "sealed.1"), ["sealed.1/sealed.mark"]);
    let two = reading_at(&setting, &fake, "dev_b", &one, 2);
    two.round(Way::Both);
    assert_eq!(two.titles(), ["antes de cifrar"]);
}

#[test]
fn a_journal_written_before_keys_turned_is_still_taken_up() {
    let (setting, fake) = drive();
    written(&setting);
    drop(turned(&fake, &setting).unwrap());
    let home = home_of(&setting, "dev_a");
    let at = home.join("sealing.json");
    let mut said: serde_json::Value = serde_json::from_slice(&std::fs::read(&at).unwrap()).unwrap();
    let fields = said.as_object_mut().unwrap();
    assert_eq!(fields["v"], 1);
    fields.remove("rekey");
    fields.remove("turned");
    std::fs::write(&at, serde_json::to_vec(&said).unwrap()).unwrap();

    to_the_end(&mut Turning::resume(fake.clone(), &home, key()).unwrap());

    assert_eq!(
        tisty_sync::sealing_in(&word(&fake)),
        tisty_sync::Sealing::Sealed(tisty_sync::SealedAs::of(CLOUD, 0))
    );
}

fn left_behind(fake: &Fake) {
    let dir = tempfile::tempdir().unwrap();
    let moved = dir.path().join("moved");
    std::fs::write(&moved, "{}").unwrap();
    fake.put(tisty_core::moved::NAMED, &moved, Expect::Any)
        .unwrap();
}

fn emptied_once_cleaned_up(setting: &Setting, fake: &Arc<Fake>) {
    let one = sealed_on(setting, fake);
    crate::wipe_behind(fake.clone(), &home_of(setting, "dev_a"), key(), CLOUD).unwrap();
    drop(switched_over(setting, fake));
    left_behind(fake);
    let last = reading_at(setting, fake, "dev_b", &one, 1);
    let there = names_under(fake, "");

    let refused = last.carrier.wipe();

    assert!(matches!(refused, Err(Trouble::KeyLeft(_))), "{refused:?}");
    assert_eq!(names_under(fake, ""), there);
    finishing(fake.clone(), setting, "dev_b", true).unwrap();
    last.carrier.wipe().unwrap();
}

#[test]
fn a_cloud_is_emptied_only_once_the_copy_of_the_key_before_is_gone() {
    let (setting, fake) = drive();

    emptied_once_cleaned_up(&setting, &fake);

    only_the_turned_mark_stays(&fake);
    assert_eq!(names_under(&fake, "sealed.1"), ["sealed.1/sealed.mark"]);
}

#[test]
fn a_turned_cloud_is_emptied_with_what_was_left_in_the_clear_and_not_what_the_person_keeps_there() {
    // Cut short, an earlier try may have taken the histories in the clear and left the documents they wrote.
    for cut_short in [false, true] {
        let (setting, fake) = drive();
        let one = sealed_on(&setting, &fake);
        rekeyed(&setting, &fake, 0);
        planted(&fake, "notas.txt");
        assert!(!names_under(&fake, "docs").is_empty());
        if cut_short {
            for name in names_under(&fake, "store/dev_a") {
                fake.delete(&name, None).unwrap();
            }
        }
        left_behind(&fake);
        let last = reading_at(&setting, &fake, "dev_b", &one, 1);

        let wiped = last
            .carrier
            .wipe_along(&crate::vouched_for(&last.here), &mut |_, _| {})
            .unwrap();

        assert_eq!((wiped.left, wiped.late), (1, false), "{cut_short}");
        let mut left = names_under(&fake, "");
        left.retain(|name| !crate::marks::is_one(name));
        left.sort();
        assert_eq!(left, [tisty_core::moved::NAMED, "notas.txt"], "{cut_short}");
        only_the_turned_mark_stays(&fake);
    }
}

#[test]
fn a_cloud_said_to_be_past_the_key_its_files_are_sealed_with_is_not_emptied() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    rekeyed(&setting, &fake, 0);
    let ahead = word(&fake).replace(&format!("{CLOUD}.1"), &format!("{CLOUD}.2"));
    planted_as(&fake, tisty_sync::NAMED, &ahead);
    left_behind(&fake);
    let last = reading_at(&setting, &fake, "dev_b", &one, 2);
    let (there, mark) = (names_under(&fake, ""), body(&fake, "sealed.1/sealed.mark"));
    assert!(there.iter().any(|name| name.starts_with("docs/")));

    let refused = last.carrier.wipe();

    assert!(matches!(refused, Err(Trouble::KeyLeft(_))), "{refused:?}");
    let now = names_under(&fake, "");
    assert!(there.iter().all(|name| now.contains(name)), "{now:?}");
    assert_eq!(body(&fake, "sealed.1/sealed.mark"), mark);
    assert_eq!(word(&fake), ahead);
}

#[test]
fn a_cloud_none_of_whose_files_open_is_not_emptied_though_its_mark_is_gone() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    fake.delete(MARK_AT, None).unwrap();
    left_behind(&fake);
    let other = CloudKey::of_turn(&Seed::from_bytes(&[9; 32]), 0);
    let there = names_under(&fake, "");
    let sealed: Arc<dyn Remote> = Arc::new(crate::Sealed::new(fake.clone(), other, CLOUD));
    let last = Cloud::over(sealed, home_of(&setting, "dev_b"));

    let refused = last.wipe();

    assert!(refused.is_err(), "{refused:?}");
    let now = names_under(&fake, "");
    assert!(there.iter().all(|name| now.contains(name)), "{now:?}");
    drop(one);
}

#[test]
fn one_damaged_file_never_keeps_a_cloud_from_being_emptied() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    planted_as(&fake, "sealed/docs/dev_a-0009.md", "x");
    left_behind(&fake);
    let last = reading_at(&setting, &fake, "dev_b", &one, 0);

    last.carrier.wipe().unwrap();

    assert!(
        names_under(&fake, "")
            .iter()
            .all(|name| !name.contains("docs/"))
    );
}

#[test]
fn a_document_left_in_the_clear_goes_with_the_next_key_as_it_would_with_the_first() {
    let at = paper_deleted_under_the_seal();
    let (setting, fake, data) = &at;
    assert!(super::wiped_knowing(&at, None).left > 0);
    rekeyed(setting, fake, 0);
    let sealed = |fake: &Fake| -> Vec<String> {
        let all = names_under(fake, "").into_iter();
        all.filter(|name| name.starts_with("sealed")).collect()
    };
    let (before, said) = (sealed(fake), word(fake));
    let wipes = |turned| {
        crate::wipe_behind_knowing(
            fake.clone(),
            &home_of(setting, "dev_a"),
            keyed(turned),
            CLOUD,
            &crate::Deleted {
                data,
                said: &|| Some([DOC.to_string()].into()),
            },
        )
    };

    assert!(wipes(0).is_err(), "the key before no longer rules");
    assert!(names_under(fake, "").contains(&PAPER.to_string()));
    let wiped = wipes(1).unwrap();

    assert_eq!((wiped.gone, wiped.left, wiped.late), (1, 0, false));
    assert!(names_under(fake, "docs").is_empty());
    assert_eq!((sealed(fake), word(fake)), (before, said));
}

#[test]
fn nothing_a_turned_cloud_seals_counts_as_left_in_the_clear() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    rekeyed(&setting, &fake, 0);

    let left = crate::cloud::sealing::left_plain(&*fake).unwrap();

    assert_eq!(left.theirs, 0, "nothing sealed counts as the person's");
    assert!(left.ours.iter().all(|name| !name.name.contains("sealed")));
    assert!(left.ours.iter().any(|seen| seen.name.starts_with("docs/")));
    drop(one);
}

#[test]
fn nothing_else_turns_until_the_copy_of_the_key_before_is_gone() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    drop(switched_over(&setting, &fake));
    let said = word(&fake);
    let home = home_of(&setting, "dev_b");

    let again = rekeying(fake.clone(), &setting, "dev_b", 1);
    assert!(matches!(again, Err(Hitch::Barred(Trouble::KeyLeft(_)))));

    assert_eq!(word(&fake), said, "refused before anything is claimed");
    assert_eq!(Turning::left(&home), None);
    finishing(fake.clone(), &setting, "dev_b", true).unwrap();
    to_the_end(&mut rekeying(fake.clone(), &setting, "dev_b", 1).unwrap());
    opens_only_with(&fake, 2);
}

fn planted(fake: &Fake, name: &str) {
    planted_as(fake, name, "left by another program");
}

fn planted_as(fake: &Fake, name: &str, said: &str) {
    let held = tempfile::tempdir().unwrap();
    let at = held.path().join("planted");
    std::fs::write(&at, said).unwrap();
    fake.put(name, &at, Expect::Any).unwrap();
}

#[test]
fn what_another_program_left_beside_the_old_copy_is_left_alone_and_holds_nothing_back() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    let strays = [
        "sealed/.DS_Store",
        "sealed/desktop.ini",
        "sealed/store/Thumbs.db",
    ];
    for stray in strays {
        planted(&fake, stray);
    }

    let mut turning = switched_over(&setting, &fake);
    to_the_end(&mut turning);

    assert_eq!(turning.unswept(), 0);
    let told = finishing(fake.clone(), &setting, "dev_b", true).unwrap();
    assert_eq!((told.gone, told.left), (0, 0));
    let there = names_under(&fake, "sealed");
    assert!(
        strays
            .iter()
            .all(|stray| there.contains(&stray.to_string())),
        "{there:?}"
    );
    rekeyed(&setting, &fake, 1);
    left_behind(&fake);
    let last = reading_at(&setting, &fake, "dev_b", &one, 2);
    last.carrier.wipe().unwrap();
}

#[test]
fn an_emptied_cloud_is_sealed_again_only_with_the_key_its_marks_tell() {
    let (setting, fake) = drive();
    emptied_once_cleaned_up(&setting, &fake);
    let back = desk(&setting, "dev_c");
    assert!(back.carrier.only_word_left(), "the marks do not count");
    fake.delete(tisty_core::moved::NAMED, None).unwrap();
    back.wrote("de vuelta en la nube");
    back.round(Way::Both);
    let home = home_of(&setting, "dev_c");
    let plain = word(&fake);
    assert_eq!(tisty_sync::sealing_in(&plain), tisty_sync::Sealing::Plain);
    assert_eq!(tisty_sync::key_turn_in(&plain), 0, "{plain}");
    assert_eq!(crate::key_turn(&home, CLOUD), 0);
    let on = |turned| Turning::begin(fake.clone(), &home, keyed(turned), CLOUD, "dev_c", Turn::On);

    assert!(matches!(on(0), Err(Hitch::Barred(Trouble::Sealed(_)))));
    assert_eq!(word(&fake), plain, "refused before anything is claimed");
    assert_eq!(Turning::left(&home), None);
    let turn = crate::turn_to_seal(&*fake, &home, CLOUD);
    assert_eq!(turn.unwrap(), 1);

    to_the_end(&mut on(1).unwrap());

    let two = reading_at(&setting, &fake, "dev_d", &back, 1);
    two.round(Way::Both);
    assert_eq!(two.titles(), ["de vuelta en la nube"]);
}

#[test]
fn a_cloud_whose_key_is_turning_is_not_emptied_until_that_is_given_up() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    let mut turning = rekeying(fake.clone(), &setting, "dev_a", 0).unwrap();
    assert!(matches!(turning.step().unwrap(), Stepped::Copying { .. }));
    assert!(names_under(&fake, "sealed.1").len() > 1);
    left_behind(&fake);

    let last = reading_at(&setting, &fake, "dev_b", &one, 0);
    let there = names_under(&fake, "");
    let refused = last.carrier.wipe();
    assert!(matches!(refused, Err(Trouble::Sealing(_))), "{refused:?}");
    assert_eq!(names_under(&fake, ""), there);

    assert!(turning.abort(|| Ok(())).unwrap());
    last.carrier.wipe().unwrap();

    assert_eq!(names_under(&fake, "sealed"), [MARK_AT.to_string()]);
    assert_eq!(names_under(&fake, "sealed.1"), Vec::<String>::new());
}

#[test]
fn a_turn_past_any_a_person_makes_is_refused_without_asking_for_its_marks() {
    let (setting, fake) = drive();
    written(&setting);
    let plain = word(&fake);
    let said = format!("{plain}sealed = \"{CLOUD}.4000000000\"\nsealing = \"rekey:resting\"\n");
    let held = tempfile::tempdir().unwrap();
    let at = held.path().join("said");
    std::fs::write(&at, &said).unwrap();
    fake.put(tisty_sync::NAMED, &at, Expect::Any).unwrap();
    let remote = Cutting::over(&fake);
    let home = home_of(&setting, "dev_a");

    let turn = crate::turn_to_seal(&*remote, &home, CLOUD);

    assert!(matches!(turn, Err(Hitch::Barred(Trouble::Shape(_)))));
    assert!(remote.calls() < 10, "{} calls", remote.calls());
    let far = Turning::begin(
        remote,
        &home,
        keyed(4_000_000_000),
        CLOUD,
        "dev_a",
        Turn::On,
    );
    assert!(matches!(far, Err(Hitch::Barred(Trouble::Shape(_)))));
    assert_eq!(word(&fake), said, "refused before anything is claimed");
}

#[test]
fn the_mark_of_a_key_done_with_is_never_taken_down() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    rekeyed(&setting, &fake, 0);

    crate::Sealed::new(fake.clone(), keyed(0), CLOUD)
        .unmark()
        .unwrap();

    only_the_turned_mark_stays(&fake);
}

#[test]
fn a_file_that_changed_in_the_old_copy_stays_even_with_the_same_size() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let mut turning = switched_over(&setting, &fake);
    let late = names_under(&fake, "sealed")
        .into_iter()
        .find(|name| name.ends_with(".tisty"))
        .unwrap();
    let mut said = body(&fake, &late);
    *said.last_mut().unwrap() ^= 1;
    let held = tempfile::tempdir().unwrap();
    let at = held.path().join("late");
    std::fs::write(&at, &said).unwrap();
    fake.put(&late, &at, Expect::Any).unwrap();

    to_the_end(&mut turning);

    assert_eq!(turning.unswept(), 1);
    assert_eq!(body(&fake, &late), said);
}

#[test]
fn a_key_done_with_opens_nothing_from_the_switch_on_even_before_the_old_copy_goes() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let home = home_of(&setting, "dev_b");
    let opens = |turned| crate::knock::opens(&*fake, &home, &keyed(turned), CLOUD).unwrap();
    assert!(opens(0));

    drop(switched_over(&setting, &fake));

    assert!(opens(1), "the key in use");
    assert!(!opens(0), "nobody hands or takes a key done with");
}

#[test]
fn a_word_from_before_the_switch_never_makes_a_rekey_forget_the_old_copy() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let home = home_of(&setting, "dev_a");
    let remote = Cutting::over(&fake);
    let mut turning = rekeying(remote.clone(), &setting, "dev_a", 0).unwrap();
    while turning.step().unwrap() != Stepped::Switched {}
    remote.word_behind(1);

    let stepped = turning.step();

    assert!(!matches!(stepped, Ok(Stepped::GaveUp)), "{stepped:?}");
    assert!(Turning::left(&home).is_some_and(|left| left.switched));
    let mut turning = Turning::resume(remote, &home, keyed(1)).unwrap();
    to_the_end(&mut turning);
    only_the_turned_mark_stays(&fake);
}

// The machine went down after the place switched and before it wrote so down, then its person gives the rekey up.
#[test]
fn giving_up_on_the_word_from_before_a_rekey_never_takes_the_new_copy_away() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let home = home_of(&setting, "dev_a");
    let remote = Cutting::over(&fake);
    let mut turning = rekeying(remote.clone(), &setting, "dev_a", 0).unwrap();
    while turning.step().unwrap() != Stepped::Settled {}
    let settled = std::fs::read(home.join("sealing.json")).unwrap();
    assert_eq!(turning.step().unwrap(), Stepped::Switched);
    std::fs::write(home.join("sealing.json"), settled).unwrap();
    let there = names_under(&fake, "sealed.1");
    let turning = Turning::resume_rekey(remote.clone(), &home, (keyed(0), keyed(1))).unwrap();
    remote.word_from(3, usize::MAX);

    let gave_up = turning.abort(|| Ok(()));

    assert!(matches!(gave_up, Err(Hitch::Changed(_))), "{gave_up:?}");
    assert_eq!(names_under(&fake, "sealed.1"), there);
    remote.word_behind(0);
    let mut turning = Turning::resume(remote, &home, keyed(1)).unwrap();
    assert_eq!(turning.step().unwrap(), Stepped::Switched);
    to_the_end(&mut turning);
    only_the_turned_mark_stays(&fake);
    opens_only_with(&fake, 1);
}

#[test]
fn a_key_the_word_does_not_name_yet_is_waited_for_and_never_judged_wrong() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let home = home_of(&setting, "dev_b");
    let remote = Cutting::over(&fake);
    to_the_end(&mut rekeying(remote.clone(), &setting, "dev_a", 0).unwrap());
    remote.word_behind(1);

    let opens = || crate::knock::opens(&*remote, &home, &keyed(1), CLOUD);

    assert!(matches!(opens(), Err(Hitch::Barred(_))));
    assert!(opens().unwrap(), "the word caught up");
}

#[test]
fn what_was_left_behind_is_never_wiped_on_an_older_word() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let home = home_of(&setting, "dev_a");
    let remote = Cutting::over(&fake);
    let mut off =
        Turning::begin(remote.clone(), &home, keyed(0), CLOUD, "dev_a", Turn::Off).unwrap();
    to_the_end(&mut off);
    let there = names_under(&fake, "");
    remote.word_from(3, usize::MAX);

    let wiped = crate::wipe_behind(remote.clone(), &home, keyed(0), CLOUD);

    assert!(wiped.is_err(), "{wiped:?}");
    assert_eq!(names_under(&fake, ""), there);
}

#[test]
fn the_keys_done_with_are_said_so_in_the_very_step_that_switches() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);

    drop(switched_over(&setting, &fake));

    assert_eq!(
        body(&fake, MARK_AT),
        tisty_share_proto::cloud::mark_turned()
    );
}

#[test]
fn an_empty_place_opened_with_the_key_of_a_cloud_is_born_sealed_with_that_very_key() {
    for turned in [0, 1] {
        let (setting, fake) = drive();
        let one = sealed_on(&setting, &fake);
        if turned == 1 {
            crate::wipe_behind(fake.clone(), &home_of(&setting, "dev_a"), key(), CLOUD).unwrap();
            rekeyed(&setting, &fake, 0);
        }
        let two = reading_at(&setting, &fake, "dev_b", &one, turned);
        two.round(Way::Both);
        let (elsewhere, empty) = drive();
        let sealed: Arc<dyn Remote> =
            Arc::new(crate::Sealed::new(empty.clone(), keyed(turned), CLOUD));
        let there = Desk {
            here: Here {
                data: two.here.data.clone(),
                aside: two.here.aside.clone(),
                device: two.here.device.clone(),
                agent: None,
            },
            carrier: Arc::new(Cloud::over(sealed, home_of(&elsewhere, "dev_b"))),
        };

        there.round(Way::Both);

        let said = tisty_sync::sealing_in(&word(&empty));
        let ours = tisty_sync::SealedAs::of(CLOUD, turned);
        assert_eq!(said, tisty_sync::Sealing::Sealed(ours));
        let three = reading_at(&elsewhere, &empty, "dev_e", &there, turned);
        three.vouches_for(&one);
        three.round(Way::Both);
        assert_eq!(three.titles(), two.titles());
    }
}

fn the_same_at(desk: &Desk, elsewhere: &Setting, there: Arc<dyn Remote>, turned: u32) -> Desk {
    let sealed: Arc<dyn Remote> = Arc::new(crate::Sealed::new(there, keyed(turned), CLOUD));
    Desk {
        here: Here {
            data: desk.here.data.clone(),
            aside: desk.here.aside.clone(),
            device: desk.here.device.clone(),
            agent: None,
        },
        carrier: Arc::new(Cloud::over(sealed, home_of(elsewhere, &desk.here.device))),
    }
}

// One that went on to the next key, and one that never heard the key changed.
fn one_ahead_and_one_behind() -> (Desk, Desk, Setting) {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    let behind = reading_at(&setting, &fake, "dev_old", &one, 0);
    behind.round(Way::Both);
    crate::wipe_behind(fake.clone(), &home_of(&setting, "dev_a"), key(), CLOUD).unwrap();
    rekeyed(&setting, &fake, 0);
    let ahead = reading_at(&setting, &fake, "dev_b", &one, 1);
    ahead.vouches_for(&behind);
    ahead.round(Way::Both);
    behind.vouches_for(&ahead);
    behind.wrote("with the key before");
    (ahead, behind, setting)
}

fn turned_away_at(desk: &Desk, elsewhere: &Setting, place: &Arc<Fake>) {
    let behind = the_same_at(desk, elsewhere, place.clone(), 0);
    let said = behind.carry(Way::Both, Holds::Everywhere);
    assert!(matches!(said, Err(Trouble::Sealed(_))), "{said:?}");
    assert_eq!(names_under(place, "sealed"), [MARK_AT.to_string()]);
}

#[test]
fn a_place_born_with_a_later_key_keeps_the_key_before_out_even_without_its_word() {
    let (ahead, behind, _setting) = one_ahead_and_one_behind();
    let (elsewhere, place) = drive();
    let there = the_same_at(&ahead, &elsewhere, place.clone(), 1);
    there.round(Way::Both);
    place.delete(tisty_sync::NAMED, None).unwrap();

    turned_away_at(&behind, &elsewhere, &place);

    there.round(Way::Both);
    let ours = tisty_sync::SealedAs::of(CLOUD, 1);
    assert_eq!(
        tisty_sync::sealing_in(&word(&place)),
        tisty_sync::Sealing::Sealed(ours)
    );
}

#[test]
fn a_place_cut_anywhere_while_it_is_born_with_a_later_key_never_lets_the_key_before_in() {
    let mut cuts = 0;
    for passing in 0.. {
        let (ahead, behind, _setting) = one_ahead_and_one_behind();
        let (elsewhere, place) = drive();
        let look = |fake: &Fake, _: Did<'_>| {
            let own = names_under(fake, "sealed.1");
            assert!(
                own.is_empty() || body(fake, MARK_AT) == tisty_share_proto::cloud::mark_turned(),
                "the key before is not done with yet: {own:?}"
            );
        };
        let cutting = Cutting::watched_by(&place, Arc::new(look));
        cutting.cut_after(passing);
        let went =
            the_same_at(&ahead, &elsewhere, cutting.clone(), 1).carry(Way::Both, Holds::Everywhere);
        if place.about(MARK_AT).unwrap().is_some() {
            turned_away_at(&behind, &elsewhere, &place);
        }
        if cutting.calls() <= passing {
            went.unwrap();
            break;
        }
        cuts += 1;
    }
    assert!(cuts > 5, "only {cuts} cuts");
}

#[test]
fn a_cloud_sent_again_whole_after_its_key_changed_still_says_the_key_before_is_done_with() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    crate::wipe_behind(fake.clone(), &home_of(&setting, "dev_a"), key(), CLOUD).unwrap();
    rekeyed(&setting, &fake, 0);
    let two = reading_at(&setting, &fake, "dev_b", &one, 1);
    two.round(Way::Both);
    for name in names_under(&fake, "") {
        fake.delete(&name, None).unwrap();
    }
    let said = two.carry(Way::Both, Holds::Everywhere);
    assert!(
        matches!(said, Err(Trouble::CloudEmptied { .. })),
        "{said:?}"
    );

    two.round(Way::Again);

    assert_eq!(
        body(&fake, MARK_AT),
        tisty_share_proto::cloud::mark_turned()
    );
}

#[test]
fn a_place_still_sealed_with_the_key_before_is_never_marked_with_a_later_one() {
    let (ahead, _, _setting) = one_ahead_and_one_behind();
    let (elsewhere, place) = drive();
    sealed_on(&elsewhere, &place);
    place.delete(tisty_sync::NAMED, None).unwrap();
    let (before, mark) = (names_under(&place, ""), body(&place, MARK_AT));

    let said =
        the_same_at(&ahead, &elsewhere, place.clone(), 1).carry(Way::Both, Holds::Everywhere);

    assert!(matches!(said, Err(Trouble::Wordless(_))), "{said:?}");
    assert_eq!(names_under(&place, ""), before);
    assert_eq!(body(&place, MARK_AT), mark);
}

#[path = "cloud_damaged_test.rs"]
mod damaged;

#[path = "cloud_heals_test.rs"]
mod heals;
