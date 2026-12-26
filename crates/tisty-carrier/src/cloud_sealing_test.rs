use std::path::Path;

use super::*;
use crate::{Stepped, Turning};
use tisty_share_proto::cloud::CloudKey;
use tisty_share_proto::seed::Seed;
use tisty_sync::Turn;

const CLOUD: &str = "store_one";

fn key() -> CloudKey {
    CloudKey::of(&Seed::from_bytes(&[7; 32]))
}

fn drive() -> (Setting, Arc<Fake>) {
    each_kind(|fake| fake).remove(0)
}

fn written(setting: &Setting) -> Desk {
    let one = desk(setting, "dev_a");
    one.wrote("antes de cifrar");
    one.filed(DOC, "# Plan\n\nantes de cifrar\n");
    one.round(Way::Both);
    one
}

fn turned(fake: &Arc<Fake>, setting: &Setting) -> Result<Turning, Hitch> {
    let plain: Arc<dyn Remote> = fake.clone();
    Turning::begin(
        plain,
        &home_of(setting, "dev_a"),
        key(),
        CLOUD,
        "dev_a",
        Turn::On,
    )
}

fn to_the_end(turning: &mut Turning) {
    for _ in 0..200 {
        if matches!(turning.step().unwrap(), Stepped::Done | Stepped::GaveUp) {
            return;
        }
    }
    panic!("the turning never ended");
}

fn word(fake: &Fake) -> String {
    let mut said = Vec::new();
    fake.fetch(tisty_sync::NAMED, 0, &mut said).unwrap();
    String::from_utf8(said).unwrap()
}

fn reading_sealed(setting: &Setting, fake: &Arc<Fake>, device: &str, from: &Desk) -> Desk {
    let base = desk(setting, device);
    let sealed: Arc<dyn Remote> = Arc::new(crate::Sealed::new(fake.clone(), key(), CLOUD));
    let reader = Desk {
        here: base.here,
        carrier: Arc::new(Cloud::over(sealed, home_of(setting, device))),
    };
    reader.vouches_for(from);
    from.vouches_for(&reader);
    reader
}

#[test]
fn a_cloud_turned_on_holds_everything_sealed_and_says_so() {
    let (setting, fake) = drive();
    let one = written(&setting);

    let mut turning = turned(&fake, &setting).unwrap();
    to_the_end(&mut turning);

    assert_eq!(
        tisty_sync::sealing_in(&word(&fake)),
        tisty_sync::Sealing::Sealed(CLOUD.into())
    );
    assert!(
        !fake.list("store").unwrap().is_empty(),
        "the plain copy is left until it is wiped"
    );
    let two = reading_sealed(&setting, &fake, "dev_b", &one);
    two.round(Way::Both);
    assert_eq!(two.titles(), vec!["antes de cifrar".to_string()]);
    assert_eq!(two.doc(DOC).as_deref(), Some("# Plan\n\nantes de cifrar\n"));
    let plain = desk(&setting, "dev_c");
    let stopped = plain.carry(Way::Both, Holds::Everywhere).err();
    assert!(matches!(stopped, Some(Trouble::Sealed(_))), "{stopped:?}");
}

#[test]
fn a_turning_given_up_before_the_switch_leaves_the_cloud_as_it_was() {
    let (setting, fake) = drive();
    let one = written(&setting);
    let before = word(&fake);
    let mut turning = turned(&fake, &setting).unwrap();
    turning.step().unwrap();

    turning.abort(|| Ok(())).unwrap();

    assert_eq!(
        tisty_sync::sealing_in(&word(&fake)),
        tisty_sync::sealing_in(&before)
    );
    assert!(!word(&fake).contains("sealing"));
    assert!(fake.list("sealed").unwrap().is_empty());
    one.wrote("después");
    assert!(one.carry(Way::Both, Holds::Everywhere).is_ok());
}

#[test]
fn a_second_machine_cannot_claim_a_cloud_another_is_turning() {
    let (setting, fake) = drive();
    written(&setting);
    let _first = turned(&fake, &setting).unwrap();
    let plain: Arc<dyn Remote> = fake.clone();

    let second = Turning::begin(
        plain,
        &home_of(&setting, "dev_b"),
        key(),
        CLOUD,
        "dev_b",
        Turn::On,
    );

    assert!(matches!(second, Err(Hitch::Barred(Trouble::Sealing(_)))));
}

#[test]
fn a_place_that_was_left_is_never_turned() {
    let (setting, fake) = drive();
    written(&setting);
    let dir = tempfile::tempdir().unwrap();
    let moved = dir.path().join("moved");
    std::fs::write(&moved, "{}").unwrap();
    fake.put(tisty_core::moved::NAMED, &moved, Expect::Any)
        .unwrap();

    assert!(matches!(
        turned(&fake, &setting),
        Err(Hitch::Barred(Trouble::Refused(_)))
    ));
}

#[test]
fn a_cut_at_any_call_is_taken_up_again_and_loses_nothing() {
    let calls = {
        let (setting, fake) = drive();
        written(&setting);
        let before = fake.counts().requests;
        to_the_end(&mut turned(&fake, &setting).unwrap());
        fake.counts().requests - before
    };
    assert!(calls > 0);
    for cut in 0..calls as usize {
        let (setting, fake) = drive();
        let one = written(&setting);
        fake.fail_after(cut, Hitch::Unreachable(None, "cut".into()));
        let plain: Arc<dyn Remote> = fake.clone();
        let home = home_of(&setting, "dev_a");
        let mut turning = turned(&fake, &setting).ok();
        let mut done = false;
        for _ in 0..200 {
            let resumed = || Turning::resume(plain.clone(), &home, key());
            let Some(mut now) = turning
                .take()
                .or_else(resumed)
                .or_else(|| turned(&fake, &setting).ok())
            else {
                continue;
            };
            match now.step() {
                Ok(Stepped::Done | Stepped::GaveUp) => {
                    done = true;
                    break;
                }
                Ok(_) => turning = Some(now),
                Err(_) => {}
            }
        }
        assert!(done, "cut {cut}: never ended");
        let two = reading_sealed(&setting, &fake, "dev_b", &one);
        two.round(Way::Both);
        assert_eq!(
            two.titles(),
            vec!["antes de cifrar".to_string()],
            "cut {cut}"
        );
    }
}

fn turning_off(fake: &Arc<Fake>, setting: &Setting) -> Result<Turning, Hitch> {
    let plain: Arc<dyn Remote> = fake.clone();
    Turning::begin(
        plain,
        &home_of(setting, "dev_a"),
        key(),
        CLOUD,
        "dev_a",
        Turn::Off,
    )
}

fn sealed_on(setting: &Setting, fake: &Arc<Fake>) -> Desk {
    let one = written(setting);
    to_the_end(&mut turned(fake, setting).unwrap());
    one
}

#[test]
fn a_cloud_turned_off_is_plain_again_with_what_was_written_while_it_was_sealed() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    let two = reading_sealed(&setting, &fake, "dev_b", &one);
    two.round(Way::Both);
    two.wrote("mientras estaba cifrada");
    two.round(Way::Both);

    to_the_end(&mut turning_off(&fake, &setting).unwrap());

    assert_eq!(
        tisty_sync::sealing_in(&word(&fake)),
        tisty_sync::Sealing::Plain
    );
    assert_eq!(
        crate::Sealed::new(fake.clone(), key(), CLOUD)
            .marked()
            .unwrap(),
        None
    );
    let plain = desk(&setting, "dev_c");
    plain.vouches_for(&one);
    plain.vouches_for(&two);
    plain.round(Way::Both);
    assert_eq!(
        plain.titles(),
        vec![
            "antes de cifrar".to_string(),
            "mientras estaba cifrada".to_string()
        ]
    );
}

#[test]
fn turning_off_given_up_leaves_the_cloud_sealed() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let turning = turning_off(&fake, &setting).unwrap();

    turning.abort(|| Ok(())).unwrap();

    assert_eq!(
        tisty_sync::sealing_in(&word(&fake)),
        tisty_sync::Sealing::Sealed(CLOUD.into())
    );
}

#[test]
fn what_a_turn_leaves_behind_goes_only_where_its_twin_stands() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let plain: Arc<dyn Remote> = fake.clone();
    let home = home_of(&setting, "dev_a");

    let gone = crate::wipe_behind(plain.clone(), &home, key(), CLOUD)
        .unwrap()
        .gone;

    assert!(gone > 0);
    let left: Vec<String> = fake
        .list("")
        .unwrap()
        .into_iter()
        .map(|one| one.name)
        .filter(|name| !name.starts_with("sealed/"))
        .collect();
    assert!(
        left.iter()
            .all(|name| crate::sealed::stays_plain(name, false)),
        "{left:?}"
    );
    to_the_end(&mut turning_off(&fake, &setting).unwrap());
    crate::wipe_behind(plain, &home, key(), CLOUD).unwrap();
    assert!(fake.list("sealed").unwrap().is_empty());
}

#[test]
fn a_wipe_says_how_much_it_left_without_a_twin_and_leaves_it_alone() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let plain: Arc<dyn Remote> = fake.clone();
    let home = home_of(&setting, "dev_a");
    let dir = tempfile::tempdir().unwrap();
    let stray = dir.path().join("stray");
    std::fs::write(&stray, b"written after the copy").unwrap();
    fake.put("docs/zzzzzzzz-0999.md", &stray, Expect::Any)
        .unwrap();

    let wiped = crate::wipe_behind(plain, &home, key(), CLOUD).unwrap();

    assert!(wiped.gone > 0);
    assert_eq!(wiped.left, 1);
    assert!(fake.about("docs/zzzzzzzz-0999.md").unwrap().is_some());
}

#[test]
fn giving_up_cut_half_way_is_undone_the_rest_of_the_way_from_the_journal() {
    let (setting, fake) = drive();
    let before = {
        written(&setting);
        word(&fake)
    };
    let turning = turned(&fake, &setting).unwrap();
    fake.fail_after(2, Hitch::Unreachable(None, "cut".into()));
    assert!(turning.abort(|| Ok(())).is_err());

    let plain: Arc<dyn Remote> = fake.clone();
    let mut left = Turning::resume(plain, &home_of(&setting, "dev_a"), key()).unwrap();

    assert_eq!(left.step().unwrap(), Stepped::GaveUp);
    assert_eq!(
        tisty_sync::sealing_in(&word(&fake)),
        tisty_sync::sealing_in(&before)
    );
    assert!(!word(&fake).contains("sealing"));
    assert!(fake.list("sealed").unwrap().is_empty());
}

#[test]
fn a_copy_of_big_files_tells_how_far_it_went_between_them() {
    let (setting, fake) = drive();
    let one = written(&setting);
    for name in ["uno.mov", "dos.mov"] {
        let big = one.kept(name, &vec![7u8; 70 * 1024]);
        one.store()
            .append(big.told(tisty_core::attach::Via::Window))
            .unwrap();
    }
    one.round(Way::Both);

    let mut turning = turned(&fake, &setting).unwrap();
    let mut told = 0;
    for _ in 0..200 {
        match turning.step().unwrap() {
            Stepped::Copying { left, .. } if left > 0 => told += 1,
            Stepped::Done | Stepped::GaveUp => break,
            _ => {}
        }
    }

    assert!(told >= 2, "both files went in one step, told {told} times");
}

#[test]
fn a_file_too_big_to_seal_is_said_never_copied_and_never_wiped() {
    let most = 64 * 1024;
    let (setting, fake) = each_kind(|fake| fake.with_most_per_file(most)).remove(0);
    let one = written(&setting);
    let big = one.kept("grande.bin", &vec![7u8; (most - 10) as usize]);
    one.store()
        .append(big.told(tisty_core::attach::Via::Window))
        .unwrap();
    one.round(Way::Both);
    let held = fake
        .list("")
        .unwrap()
        .into_iter()
        .map(|seen| seen.name)
        .find(|name| name.starts_with(&format!("{}/", tisty_sync::HELD)))
        .expect("the attachment went up plain");

    let mut turning = turned(&fake, &setting).unwrap();
    while turning.refused().is_empty() {
        turning.step().unwrap();
    }
    assert!(
        turning.refused().contains_key(&held),
        "{:?}",
        turning.refused()
    );
    to_the_end(&mut turning);
    let plain: Arc<dyn Remote> = fake.clone();
    crate::wipe_behind(plain, &home_of(&setting, "dev_a"), key(), CLOUD).unwrap();

    assert!(
        fake.about(&held).unwrap().is_some(),
        "{} was wiped with no twin",
        big.sha256
    );
}

#[test]
fn giving_up_taken_up_again_never_undoes_a_cloud_another_machine_sealed_since() {
    let (setting, fake) = drive();
    let one = written(&setting);
    let mine = turned(&fake, &setting).unwrap();
    fake.fail_after(3, Hitch::Unreachable(None, "cut".into()));
    assert!(mine.abort(|| Ok(())).is_err());
    let plain: Arc<dyn Remote> = fake.clone();
    let mut theirs = Turning::begin(
        plain.clone(),
        &home_of(&setting, "dev_b"),
        key(),
        CLOUD,
        "dev_b",
        Turn::On,
    )
    .unwrap();
    to_the_end(&mut theirs);

    let mut left = Turning::resume(plain, &home_of(&setting, "dev_a"), key()).unwrap();
    assert_eq!(left.step().unwrap(), Stepped::GaveUp);

    let two = reading_sealed(&setting, &fake, "dev_c", &one);
    two.round(Way::Both);
    assert_eq!(two.titles(), vec!["antes de cifrar".to_string()]);
}

#[test]
fn turning_off_never_takes_a_file_that_was_too_big_to_seal_for_gone() {
    let most = 64 * 1024;
    let (setting, fake) = each_kind(|fake| fake.with_most_per_file(most)).remove(0);
    let one = written(&setting);
    let big = one.kept("grande.bin", &vec![7u8; (most - 10) as usize]);
    one.store()
        .append(big.told(tisty_core::attach::Via::Window))
        .unwrap();
    one.round(Way::Both);
    to_the_end(&mut turned(&fake, &setting).unwrap());
    let held_name = fake
        .list("")
        .unwrap()
        .into_iter()
        .map(|seen| seen.name)
        .find(|name| name.starts_with(&format!("{}/", tisty_sync::HELD)))
        .unwrap();

    to_the_end(&mut turning_off(&fake, &setting).unwrap());

    assert!(fake.about(&held_name).unwrap().is_some());
}

#[test]
fn giving_up_a_turn_off_takes_away_the_plain_copies_it_wrote() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let plain: Arc<dyn Remote> = fake.clone();
    crate::wipe_behind(plain, &home_of(&setting, "dev_a"), key(), CLOUD).unwrap();
    let mut turning = turning_off(&fake, &setting).unwrap();
    turning.step().unwrap();

    turning.abort(|| Ok(())).unwrap();

    let left: Vec<String> = fake
        .list("")
        .unwrap()
        .into_iter()
        .map(|one| one.name)
        .filter(|name| !name.starts_with("sealed/"))
        .filter(|name| !crate::sealed::stays_plain(name, false))
        .collect();
    assert!(left.is_empty(), "plain copies stayed: {left:?}");
}

#[test]
fn turning_off_with_another_phrase_is_refused_before_anything_is_claimed() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let plain: Arc<dyn Remote> = fake.clone();
    let before = word(&fake);
    let other = CloudKey::of(&Seed::from_bytes(&[8; 32]));

    let refused = Turning::begin(
        plain,
        &home_of(&setting, "dev_a"),
        other,
        CLOUD,
        "dev_a",
        Turn::Off,
    );

    assert!(matches!(
        refused,
        Err(Hitch::Barred(Trouble::OtherPhrase(_)))
    ));
    assert_eq!(
        tisty_sync::sealing_in(&word(&fake)),
        tisty_sync::sealing_in(&before)
    );
    assert!(!word(&fake).contains("sealing"));
}

#[test]
fn a_turn_is_never_begun_over_one_left_unfinished() {
    let (setting, fake) = drive();
    written(&setting);
    let _left = turned(&fake, &setting).unwrap();

    let again = turned(&fake, &setting);

    assert!(matches!(again, Err(Hitch::Barred(Trouble::Sealing(_)))));
}

#[test]
fn a_stale_copy_of_a_file_now_too_big_for_the_other_side_is_taken_away() {
    let most = 64 * 1024;
    let (setting, fake) = each_kind(|fake| fake.with_most_per_file(most)).remove(0);
    let one = written(&setting);
    let small = one.kept("crece.bin", &vec![7u8; 1000]);
    one.store()
        .append(small.told(tisty_core::attach::Via::Window))
        .unwrap();
    one.round(Way::Both);
    let held_name = fake
        .list("")
        .unwrap()
        .into_iter()
        .map(|seen| seen.name)
        .find(|name| name.starts_with(&format!("{}/", tisty_sync::HELD)))
        .unwrap();
    let sealed = crate::Sealed::new(fake.clone(), key(), CLOUD);
    let dir = tempfile::tempdir().unwrap();
    let stale = dir.path().join("stale");
    std::fs::write(&stale, b"old").unwrap();
    sealed.put(&held_name, &stale, Expect::Any).unwrap();
    let big = dir.path().join("big");
    std::fs::write(&big, vec![9u8; (most - 10) as usize]).unwrap();
    fake.put(&held_name, &big, Expect::Any).unwrap();

    to_the_end(&mut turned(&fake, &setting).unwrap());

    assert!(
        sealed.about(&held_name).unwrap().is_none(),
        "the stale sealed copy stayed"
    );
}

#[test]
fn another_machine_s_claim_is_given_up_only_once_it_is_old_enough() {
    let (setting, fake) = drive();
    written(&setting);
    let mut theirs = turned(&fake, &setting).unwrap();
    theirs.step().unwrap();
    let plain: Arc<dyn Remote> = fake.clone();
    let home = home_of(&setting, "dev_b");
    let week = 7 * 24 * 60 * 60;

    let given = |idle: u64| Turning::orphaned(plain.clone(), &home, key(), CLOUD, idle, |_| Ok(()));
    assert_eq!(given(week).unwrap(), None);
    assert!(tisty_sync::sealing_in(&word(&fake)) != tisty_sync::Sealing::Plain);

    assert_eq!(given(0).unwrap(), Some(Turn::On));
    assert_eq!(Turning::left(&home), None);
    assert_eq!(
        tisty_sync::sealing_in(&word(&fake)),
        tisty_sync::Sealing::Plain
    );
    assert!(fake.list("sealed").unwrap().is_empty());
}

#[test]
fn a_turn_left_half_way_says_which_way_without_the_key_and_the_size_it_turns() {
    let (setting, fake) = drive();
    written(&setting);
    let home = home_of(&setting, "dev_a");
    assert_eq!(Turning::left(&home), None);
    assert!(crate::turn_size(&*fake).unwrap() > 0);

    let _turning = turned(&fake, &setting).unwrap();

    assert!(Turning::left(&home).is_some_and(|left| left.on));
}

#[test]
fn another_machine_s_turn_off_given_up_takes_away_the_plain_copies_it_wrote() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let plain: Arc<dyn Remote> = fake.clone();
    crate::wipe_behind(plain.clone(), &home_of(&setting, "dev_a"), key(), CLOUD).unwrap();
    let mut theirs = turning_off(&fake, &setting).unwrap();
    theirs.step().unwrap();
    let mut told = None;

    let given = Turning::orphaned(
        plain,
        &home_of(&setting, "dev_b"),
        key(),
        CLOUD,
        0,
        |turn| {
            told = Some(turn);
            Ok(())
        },
    );

    assert_eq!(given.unwrap(), Some(Turn::Off));
    assert_eq!(told, Some(Turn::Off));
    assert_eq!(
        tisty_sync::sealing_in(&word(&fake)),
        tisty_sync::Sealing::Sealed(CLOUD.into())
    );
    let left: Vec<String> = fake
        .list("")
        .unwrap()
        .into_iter()
        .map(|one| one.name)
        .filter(|name| !name.starts_with("sealed/"))
        .filter(|name| !crate::sealed::stays_plain(name, false))
        .collect();
    assert!(left.is_empty(), "plain copies stayed: {left:?}");
}

#[test]
fn giving_up_refused_before_it_starts_leaves_the_turn_going() {
    let (setting, fake) = drive();
    written(&setting);
    let mut turning = turned(&fake, &setting).unwrap();
    turning.step().unwrap();
    let plain: Arc<dyn Remote> = fake.clone();
    let home = home_of(&setting, "dev_a");

    let refused = Turning::resume(plain.clone(), &home, key())
        .unwrap()
        .abort(|| Err(Hitch::Broke("the log could not be written".into())));

    assert!(refused.is_err());
    to_the_end(&mut Turning::resume(plain, &home, key()).unwrap());
    assert_eq!(
        tisty_sync::sealing_in(&word(&fake)),
        tisty_sync::Sealing::Sealed(CLOUD.into())
    );
}

#[test]
fn giving_up_a_turn_that_already_switched_says_so_and_undoes_nothing() {
    let (setting, fake) = drive();
    written(&setting);
    let plain: Arc<dyn Remote> = fake.clone();
    let home = home_of(&setting, "dev_a");
    let mut turning = turned(&fake, &setting).unwrap();
    let late = Turning::resume(plain, &home, key()).unwrap();
    to_the_end(&mut turning);

    assert!(!late.abort(|| panic!("nothing is undone")).unwrap());
    assert_eq!(
        tisty_sync::sealing_in(&word(&fake)),
        tisty_sync::Sealing::Sealed(CLOUD.into())
    );
}

const MARK_AT: &str = "sealed/sealed.mark";

// Cuts one call of the machines and none of the test's own reads, and looks at the place after every write of theirs.
pub(super) struct Cutting {
    fake: Arc<Fake>,
    left: std::sync::Mutex<std::collections::VecDeque<bool>>,
    calls: std::sync::atomic::AtomicUsize,
    watched: bool,
}

impl Cutting {
    pub(super) fn over(fake: &Arc<Fake>) -> Arc<Self> {
        Arc::new(Self {
            fake: fake.clone(),
            left: Default::default(),
            calls: Default::default(),
            watched: false,
        })
    }

    fn watching(fake: &Arc<Fake>) -> Arc<Self> {
        Arc::new(Self {
            fake: fake.clone(),
            left: Default::default(),
            calls: Default::default(),
            watched: true,
        })
    }

    pub(super) fn cut_after(&self, passing: usize) {
        let mut left = self.left.lock().unwrap();
        left.extend(std::iter::repeat_n(false, passing));
        left.push_back(true);
    }

    fn calls(&self) -> usize {
        self.calls.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn gate(&self) -> Result<(), Hitch> {
        self.calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        match self.left.lock().unwrap().pop_front() {
            Some(true) => Err(Hitch::Unreachable(None, "cut".into())),
            _ => Ok(()),
        }
    }

    fn look(&self) {
        if !self.watched {
            return;
        }
        let said = word(&self.fake);
        assert!(
            !said.contains("rekey:resting") || tisty_sync::sealed_in(&said).is_some(),
            "resting with nothing sealed: {said}"
        );
        assert_eq!(
            self.fake.copies_of(MARK_AT),
            1,
            "the first mark went: {said}"
        );
    }
}

impl Remote for Cutting {
    fn limits(&self) -> crate::Limits {
        self.fake.limits()
    }

    fn list(&self, under: &str) -> Result<Vec<crate::Seen>, Hitch> {
        self.gate()?;
        self.fake.list(under)
    }

    fn fetch(
        &self,
        name: &str,
        from: u64,
        into: &mut dyn std::io::Write,
    ) -> Result<crate::Seen, Hitch> {
        self.gate()?;
        self.fake.fetch(name, from, into)
    }

    fn put(&self, name: &str, from: &Path, expect: Expect) -> Result<crate::Seen, Hitch> {
        self.gate()?;
        let seen = self.fake.put(name, from, expect);
        self.look();
        seen
    }

    fn delete(&self, name: &str, expect: Option<&str>) -> Result<(), Hitch> {
        self.gate()?;
        let gone = self.fake.delete(name, expect);
        self.look();
        gone
    }

    fn hash_of(&self, local: &Path) -> std::io::Result<String> {
        self.fake.hash_of(local)
    }

    fn renamed(&self, from: &str, to: &str) -> Result<(), Hitch> {
        self.gate()?;
        let moved = self.fake.renamed(from, to);
        self.look();
        moved
    }

    fn about(&self, name: &str) -> Result<Option<crate::Seen>, Hitch> {
        self.gate()?;
        self.fake.about(name)
    }

    fn changes(&self, since: Option<&str>) -> Result<crate::Changes, Hitch> {
        self.gate()?;
        self.fake.changes(since)
    }

    fn hears(&self, since: &str) -> Option<Box<dyn crate::Watch>> {
        self.fake.hears(since)
    }

    fn lends(&self, name: &str) -> Result<Option<String>, Hitch> {
        self.fake.lends(name)
    }

    fn room(&self) -> Result<Option<u64>, Hitch> {
        self.fake.room()
    }

    fn spent_beyond(&self) -> u64 {
        self.fake.spent_beyond()
    }

    fn moved_on(&self) {
        self.fake.moved_on();
    }

    fn root(&self) -> &str {
        self.fake.root()
    }

    fn mark_up(&self) -> Result<(), Hitch> {
        self.fake.mark_up()
    }

    fn other_keys_emptied(&self) -> Result<usize, Hitch> {
        self.fake.other_keys_emptied()
    }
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

fn rekeyed(setting: &Setting, fake: &Arc<Fake>, from: u32) {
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

fn reading_at(setting: &Setting, fake: &Arc<Fake>, device: &str, from: &Desk, turned: u32) -> Desk {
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
        tisty_sync::Sealing::Sealed("store_one.1".into())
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
        tisty_sync::Sealing::Sealed(CLOUD.into())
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
        tisty_sync::Sealing::Sealed(CLOUD.into())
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
        let remote = Cutting::watching(&fake);
        to_the_end(&mut rekeying(remote.clone(), &setting, "dev_a", 0).unwrap());
        remote.calls()
    };
    assert!(calls > 0);
    for cut in 0..calls {
        let (setting, fake) = drive();
        let one = sealed_on(&setting, &fake);
        let remote = Cutting::watching(&fake);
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
            tisty_sync::Sealing::Sealed("store_one.1".into()),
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
        let remote = Cutting::watching(&fake);
        finishing(remote.clone(), &setting, "dev_b", false).unwrap();
        remote.calls()
    };
    assert!(calls > 0);
    for cut in 0..calls {
        let (setting, fake) = drive();
        let one = sealed_on(&setting, &fake);
        drop(switched_over(&setting, &fake));
        assert!(stands(&setting, &fake), "cut {cut}");
        assert!(names_under(&fake, "sealed").len() > 1, "cut {cut}");
        let remote = Cutting::watching(&fake);
        remote.cut_after(cut);

        let _ = finishing(remote.clone(), &setting, "dev_b", false);
        let wiped = finishing(remote.clone(), &setting, "dev_b", false).unwrap();
        let again = finishing(remote, &setting, "dev_b", false).unwrap();

        assert_eq!((wiped.left, again.left, again.gone), (0, 0, 0), "cut {cut}");
        only_the_turned_mark_stays(&fake);
        let two = reading_at(&setting, &fake, "dev_c", &one, 1);
        two.round(Way::Both);
        assert_eq!(two.titles(), ["antes de cifrar"], "cut {cut}");
    }
}

#[test]
fn a_file_changed_in_the_new_copy_keeps_the_old_one_until_the_person_asks() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    drop(switched_over(&setting, &fake));
    let name = doc_name();
    let old = format!("sealed/{name}");
    assert!(fake.about(&old).unwrap().is_some());
    let dir = tempfile::tempdir().unwrap();
    let longer = dir.path().join("longer");
    std::fs::write(&longer, "# Plan\n\nantes de cifrar y bastante mas\n").unwrap();
    crate::Sealed::new(fake.clone(), keyed(1), CLOUD)
        .put(&name, &longer, Expect::Any)
        .unwrap();

    let wiped = finishing(fake.clone(), &setting, "dev_b", false).unwrap();

    assert_eq!(wiped.left, 1);
    assert!(fake.about(&old).unwrap().is_some());
    let asked = finishing(fake.clone(), &setting, "dev_b", true).unwrap();
    assert_eq!((asked.gone, asked.left), (1, 0));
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
fn a_cloud_turned_off_from_a_turned_key_is_sealed_again_only_with_that_key_or_a_later_one() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    rekeyed(&setting, &fake, 0);
    let begin = |device: &str, turned: u32, way: Turn| {
        Turning::begin(
            fake.clone(),
            &home_of(&setting, device),
            keyed(turned),
            CLOUD,
            device,
            way,
        )
    };

    to_the_end(&mut begin("dev_a", 1, Turn::Off).unwrap());

    let plain = word(&fake);
    assert_eq!(
        tisty_sync::sealing_in(&plain),
        tisty_sync::Sealing::Plain,
        "{plain}"
    );
    assert!(!plain.contains("rekey:resting"), "{plain}");
    assert!(plain.contains("key_turn = 1"), "{plain}");
    for device in ["dev_a", "dev_b"] {
        let refused = begin(device, 0, Turn::On);
        assert!(
            matches!(refused, Err(Hitch::Barred(Trouble::Sealed(_)))),
            "{device}"
        );
        assert_eq!(word(&fake), plain, "{device} claimed");
        assert_eq!(Turning::left(&home_of(&setting, device)), None);
    }

    to_the_end(&mut begin("dev_a", 1, Turn::On).unwrap());

    let again = word(&fake);
    assert_eq!(
        tisty_sync::sealing_in(&again),
        tisty_sync::Sealing::Sealed("store_one.1".into())
    );
    assert!(again.contains("rekey:resting"), "{again}");
    let two = reading_at(&setting, &fake, "dev_b", &one, 1);
    two.round(Way::Both);
    assert_eq!(two.titles(), ["antes de cifrar"]);
}

fn turning_turned(remote: &Arc<Cutting>, setting: &Setting, way: Turn) -> Result<Turning, Hitch> {
    Turning::begin(
        remote.clone(),
        &home_of(setting, "dev_a"),
        keyed(1),
        CLOUD,
        "dev_a",
        way,
    )
}

fn off_and_on_again(remote: &Arc<Cutting>, setting: &Setting, cut: usize) {
    for way in [Turn::Off, Turn::On] {
        driven(
            remote,
            setting,
            None,
            || turning_turned(remote, setting, way),
            (0, 1),
            cut,
        );
    }
}

#[test]
fn turning_a_turned_cloud_off_and_on_survives_a_cut_at_any_call_and_never_rests_unsealed() {
    let calls = {
        let (setting, fake) = drive();
        sealed_on(&setting, &fake);
        rekeyed(&setting, &fake, 0);
        let remote = Cutting::watching(&fake);
        off_and_on_again(&remote, &setting, 0);
        remote.calls()
    };
    assert!(calls > 0);
    for cut in 0..calls {
        let (setting, fake) = drive();
        let one = sealed_on(&setting, &fake);
        rekeyed(&setting, &fake, 0);
        let remote = Cutting::watching(&fake);
        remote.cut_after(cut);

        off_and_on_again(&remote, &setting, cut);

        assert_eq!(
            tisty_sync::sealing_in(&word(&fake)),
            tisty_sync::Sealing::Sealed("store_one.1".into()),
            "cut {cut}"
        );
        let two = reading_at(&setting, &fake, "dev_b", &one, 1);
        two.round(Way::Both);
        assert_eq!(two.titles(), ["antes de cifrar"], "cut {cut}");
    }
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
        Off,
        On,
        Rekey,
    }
    for given in [Given::Off, Given::On, Given::Rekey] {
        let begun = |cut: Option<usize>| {
            let (setting, fake) = drive();
            sealed_on(&setting, &fake);
            rekeyed(&setting, &fake, 0);
            let remote = Cutting::watching(&fake);
            if let Given::On = given {
                let mut off = turning_turned(&remote, &setting, Turn::Off).unwrap();
                to_the_end(&mut off);
            }
            let before = tisty_sync::sealing_in(&word(&fake));
            let mut turning = match given {
                Given::Off => turning_turned(&remote, &setting, Turn::Off),
                Given::On => turning_turned(&remote, &setting, Turn::On),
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
        tisty_sync::Sealing::Sealed("store_one.2".into())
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
        tisty_sync::Sealing::Sealed(CLOUD.into())
    );
}

fn left_behind(fake: &Fake) {
    let dir = tempfile::tempdir().unwrap();
    let moved = dir.path().join("moved");
    std::fs::write(&moved, "{}").unwrap();
    fake.put(tisty_core::moved::NAMED, &moved, Expect::Any)
        .unwrap();
}

fn emptied_with_an_old_copy(setting: &Setting, fake: &Arc<Fake>) -> usize {
    let one = sealed_on(setting, fake);
    crate::wipe_behind(fake.clone(), &home_of(setting, "dev_a"), key(), CLOUD).unwrap();
    drop(switched_over(setting, fake));
    left_behind(fake);
    let last = reading_at(setting, fake, "dev_b", &one, 1);
    last.carrier.wipe().unwrap()
}

#[test]
fn emptying_a_cloud_takes_away_what_the_key_before_still_seals() {
    let (setting, fake) = drive();
    let there = {
        let (setting, fake) = drive();
        sealed_on(&setting, &fake);
        drop(switched_over(&setting, &fake));
        names_under(&fake, "sealed").len() - 1 + names_under(&fake, "sealed.1").len() - 1
    };

    let gone = emptied_with_an_old_copy(&setting, &fake);

    only_the_turned_mark_stays(&fake);
    assert_eq!(names_under(&fake, "sealed.1"), ["sealed.1/sealed.mark"]);
    assert!(gone >= there, "{gone} went of {there}");
}

#[test]
fn an_emptied_cloud_is_sealed_again_only_with_the_key_its_marks_tell() {
    let (setting, fake) = drive();
    emptied_with_an_old_copy(&setting, &fake);
    fake.delete(tisty_core::moved::NAMED, None).unwrap();
    let back = desk(&setting, "dev_c");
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
    let turn = crate::turn_to_seal(&*fake, &home, &keyed(0), CLOUD);
    assert_eq!(turn.unwrap(), 1);

    to_the_end(&mut on(1).unwrap());

    let two = reading_at(&setting, &fake, "dev_d", &back, 1);
    two.round(Way::Both);
    assert_eq!(two.titles(), ["de vuelta en la nube"]);
}

#[test]
fn a_cloud_turned_off_and_then_emptied_still_tells_which_keys_are_done_with() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    rekeyed(&setting, &fake, 0);
    let remote = Cutting::over(&fake);
    to_the_end(&mut turning_turned(&remote, &setting, Turn::Off).unwrap());
    let home = home_of(&setting, "dev_a");
    crate::wipe_behind(fake.clone(), &home, keyed(1), CLOUD).unwrap();
    left_behind(&fake);

    one.carrier.wipe().unwrap();

    only_the_turned_mark_stays(&fake);
    assert_eq!(
        names_under(&fake, ""),
        [tisty_core::moved::NAMED, "sealed/sealed.mark"]
    );
    assert!(one.carrier.only_word_left(), "nothing but the word counts");
    fake.delete(tisty_core::moved::NAMED, None).unwrap();
    let back = desk(&setting, "dev_c");
    back.round(Way::Both);
    let home = home_of(&setting, "dev_c");
    let turn = crate::turn_to_seal(&*fake, &home, &keyed(0), CLOUD);
    assert_eq!(turn.unwrap(), 1);
}

#[test]
fn a_cloud_emptied_while_its_key_turns_keeps_nothing_of_the_copy_under_way() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    let mut turning = rekeying(fake.clone(), &setting, "dev_a", 0).unwrap();
    assert!(matches!(turning.step().unwrap(), Stepped::Copying { .. }));
    assert!(names_under(&fake, "sealed.1").len() > 1);
    left_behind(&fake);

    let last = reading_at(&setting, &fake, "dev_b", &one, 0);
    last.carrier.wipe().unwrap();

    assert_eq!(names_under(&fake, "sealed.1"), Vec::<String>::new());
}

#[test]
fn a_turn_past_any_a_person_makes_is_refused_without_asking_for_its_marks() {
    let (setting, fake) = drive();
    written(&setting);
    let plain = word(&fake);
    let said = format!("{plain}key_turn = 4000000000\n");
    let held = tempfile::tempdir().unwrap();
    let at = held.path().join("said");
    std::fs::write(&at, &said).unwrap();
    fake.put(tisty_sync::NAMED, &at, Expect::Any).unwrap();
    let remote = Cutting::over(&fake);
    let home = home_of(&setting, "dev_a");

    let turn = crate::turn_to_seal(&*remote, &home, &keyed(0), CLOUD);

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
fn a_cloud_turned_off_before_the_old_copy_went_still_tells_which_keys_are_done_with() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    drop(switched_over(&setting, &fake));
    let home = home_of(&setting, "dev_b");
    let off = Turning::begin(fake.clone(), &home, keyed(1), CLOUD, "dev_b", Turn::Off);
    to_the_end(&mut off.unwrap());
    crate::wipe_behind(fake.clone(), &home, keyed(1), CLOUD).unwrap();
    left_behind(&fake);

    one.carrier.wipe().unwrap();

    only_the_turned_mark_stays(&fake);
}
