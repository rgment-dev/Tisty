use super::*;
use crate::{Seen, Stepped, Turning};
use std::path::{Path, PathBuf};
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
fn a_finished_turn_is_brought_in_without_waiting_for_the_provider_s_pace() {
    let (setting, fake) = drive();
    let home = home_of(&setting, "dev_a");
    let one = written(&setting);
    let heard = || tisty_sync::sealing_of(&crate::mirrored_at(&home));
    let mut turning = turned(&fake, &setting).unwrap();
    let _ = one.carry(Way::Both, Holds::Everywhere);
    assert_eq!(heard(), tisty_sync::Sealing::Copying(Turn::On));
    let during = one.carrier.stirring();
    to_the_end(&mut turning);
    assert_eq!(one.carrier.stirring(), during);

    crate::stirred_here(&home);

    assert_ne!(one.carrier.stirring(), during);
    let sealed = reading_sealed(&setting, &fake, "dev_a", &one);
    sealed.round(Way::Pull);
    let done = tisty_sync::SealedAs::of(CLOUD, 0);
    assert_eq!(heard(), tisty_sync::Sealing::Sealed(done));
}

#[test]
fn a_look_under_way_when_the_turn_ends_does_not_take_its_mark_back() {
    let room = tempfile::tempdir().unwrap();
    let home = room.path();
    let looking = crate::cloud::stir_at(home);
    let read = looking.mark;

    crate::stirred_here(home);

    assert_ne!(crate::cloud::stir_asked(home, read, looking), read);
    assert_ne!(crate::cloud::stir_at(home).mark, read);
}

#[test]
fn a_cloud_turned_on_holds_everything_sealed_and_says_so() {
    let (setting, fake) = drive();
    let one = written(&setting);

    let mut turning = turned(&fake, &setting).unwrap();
    to_the_end(&mut turning);

    assert_eq!(
        tisty_sync::sealing_in(&word(&fake)),
        tisty_sync::Sealing::Sealed(tisty_sync::SealedAs::of(CLOUD, 0))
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
        tisty_sync::Sealing::Sealed(tisty_sync::SealedAs::of(CLOUD, 0))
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

const LIVE: &str = "store/dev_a/active.tisty";
const PAPER: &str = "docs/dev_a-0001.md";

fn put_at(remote: &dyn Remote, name: &str, said: &[u8]) {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().join("said");
    std::fs::write(&at, said).unwrap();
    remote.put(name, &at, Expect::Any).unwrap();
}

fn read_at(remote: &dyn Remote, name: &str) -> Vec<u8> {
    let mut said = Vec::new();
    remote.fetch(name, 0, &mut said).unwrap();
    said
}

// A live segment as its own computer leaves it: these lines, and after them a seal that says its number.
fn live_of(number: u32, said: &str) -> Vec<u8> {
    let seal = tisty_core::seal::Seal {
        seg: number,
        at: 0,
        tip: [0; 32],
        n: 1,
        closed: false,
    };
    let key = tisty_core::signing::SigningKey::from_bytes(&[3; 32]);
    format!("{said}{}", tisty_core::seal::line(&key, "dev_b", &seal)).into_bytes()
}

fn in_the_clear(fake: &Fake) -> Vec<String> {
    fake.list("")
        .unwrap()
        .into_iter()
        .map(|one| one.name)
        .filter(|name| crate::cloud::sealing::ours_to_turn(name, false))
        .collect()
}

fn sealed_of(fake: &Arc<Fake>) -> crate::Sealed<Arc<dyn Remote>> {
    crate::Sealed::new(fake.clone() as Arc<dyn Remote>, key(), CLOUD)
}

fn wiped(setting: &Setting, fake: &Arc<Fake>) -> Result<crate::Wiped, Hitch> {
    crate::wipe_behind(fake.clone(), &home_of(setting, "dev_a"), key(), CLOUD)
}

#[test]
fn the_plain_copy_goes_whole_though_the_computer_went_on_writing_under_the_seal() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    let now = reading_sealed(&setting, &fake, "dev_a", &one);
    now.wrote("después de cifrar");
    now.edited(DOC, "# Plan\n\nescrito otra vez, después de cifrar\n");
    now.round(Way::Both);
    assert!(read_at(&sealed_of(&fake), LIVE).len() > read_at(&*fake, LIVE).len());

    let wiped = wiped(&setting, &fake).unwrap();

    assert_eq!((wiped.left, wiped.late), (0, false));
    assert!(in_the_clear(&fake).is_empty());
}

#[test]
fn the_plain_copy_goes_whole_though_a_segment_closed_under_the_seal() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let sealed = sealed_of(&fake);
    let mut closed = read_at(&sealed, LIVE);
    closed.extend(b"more\n");
    put_at(&sealed, "store/dev_a/000001.tisty", &closed);
    put_at(&sealed, LIVE, b"new\n");

    let wiped = wiped(&setting, &fake).unwrap();

    assert_eq!((wiped.left, wiped.late), (0, false));
    assert!(in_the_clear(&fake).is_empty());
}

#[test]
fn a_computer_that_wrote_in_the_clear_after_the_copy_keeps_its_whole_history_there() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let sealed = sealed_of(&fake);
    for remote in [&*fake as &dyn Remote, &sealed] {
        put_at(
            remote,
            "store/dev_b/000001.tisty",
            b"a long closed segment\n",
        );
        put_at(remote, "store/dev_b/active.tisty", &live_of(2, "one\n"));
    }
    put_at(
        &*fake,
        "store/dev_b/active.tisty",
        &live_of(2, "one\nlate\n"),
    );
    put_at(&*fake, PAPER, b"other words, of another length");

    for _ in 0..2 {
        let wiped = wiped(&setting, &fake).unwrap();

        assert_eq!((wiped.left, wiped.late), (3, true));
        assert_eq!(
            in_the_clear(&fake),
            [
                PAPER,
                "store/dev_b/000001.tisty",
                "store/dev_b/active.tisty"
            ]
        );
    }

    put_at(
        &sealed,
        "store/dev_b/active.tisty",
        &live_of(2, "one\nlate\nand on\n"),
    );
    let wiped = wiped(&setting, &fake).unwrap();
    assert_eq!((wiped.gone, wiped.left, wiped.late), (3, 0, false));
}

// An earlier Tisty stopped half way: the last closed segment went, and the live one tells what was written late.
#[test]
fn what_was_written_late_stays_though_an_earlier_wipe_took_the_segment_before_it() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let sealed = sealed_of(&fake);
    let live = String::from_utf8(read_at(&*fake, LIVE)).unwrap();
    let third = live.replace("\"seg\":1", "\"seg\":3");
    let long = [live.as_bytes(), b"and longer than anything below\n"].concat();
    put_at(&*fake, "store/dev_a/000001.tisty", &long);
    for closed in ["store/dev_a/000001.tisty", "store/dev_a/000002.tisty"] {
        put_at(&sealed, closed, &long);
    }
    put_at(&sealed, LIVE, third.as_bytes());
    put_at(&*fake, LIVE, format!("{third}late\n").as_bytes());

    let kept = wiped(&setting, &fake).unwrap();

    assert_eq!((kept.left, kept.late), (2, true));
    assert_eq!(in_the_clear(&fake), ["store/dev_a/000001.tisty", LIVE]);

    put_at(&*fake, LIVE, third.as_bytes());
    let gone = wiped(&setting, &fake).unwrap();
    assert_eq!((gone.gone, gone.left, gone.late), (2, 0, false));
}

// The closed segment went up and the live one after it did not yet: the sealed one is still the longer one before.
#[test]
fn what_was_written_late_stays_though_the_sealed_live_segment_before_it_is_bigger() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let sealed = sealed_of(&fake);
    let first = live_of(1, "a long segment, that closed since\n");
    for remote in [&*fake as &dyn Remote, &sealed] {
        put_at(remote, "store/dev_b/000001.tisty", &first);
    }
    put_at(&sealed, "store/dev_b/active.tisty", &first);
    put_at(&*fake, "store/dev_b/active.tisty", &live_of(2, "late\n"));

    let kept = wiped(&setting, &fake).unwrap();

    assert_eq!((kept.left, kept.late), (2, true));
    assert_eq!(
        in_the_clear(&fake),
        ["store/dev_b/000001.tisty", "store/dev_b/active.tisty"]
    );

    put_at(&*fake, "store/dev_b/active.tisty", &first);
    put_at(&sealed, "store/dev_b/active.tisty", &live_of(2, "on\n"));
    let gone = wiped(&setting, &fake).unwrap();
    assert_eq!((gone.gone, gone.left, gone.late), (2, 0, false));
}

/// Someone else writes a file right before it is asked to go.
struct WrittenMeanwhile {
    fake: Arc<Fake>,
    name: &'static str,
    said: std::sync::Mutex<Option<&'static [u8]>>,
}

impl Remote for WrittenMeanwhile {
    fn limits(&self) -> crate::Limits {
        self.fake.limits()
    }

    fn list(&self, under: &str) -> Result<Vec<Seen>, Hitch> {
        self.fake.list(under)
    }

    fn fetch(&self, name: &str, from: u64, into: &mut dyn std::io::Write) -> Result<Seen, Hitch> {
        self.fake.fetch(name, from, into)
    }

    fn put(&self, name: &str, from: &Path, expect: Expect) -> Result<Seen, Hitch> {
        self.fake.put(name, from, expect)
    }

    fn delete(&self, name: &str, expect: Option<&str>) -> Result<(), Hitch> {
        if name == self.name
            && let Some(said) = self.said.lock().unwrap().take()
        {
            put_at(&*self.fake, name, said);
        }
        self.fake.delete(name, expect)
    }

    fn hash_of(&self, local: &Path) -> std::io::Result<String> {
        self.fake.hash_of(local)
    }

    fn root(&self) -> &str {
        self.fake.root()
    }
}

#[test]
fn what_changes_between_the_look_and_the_wipe_stays_and_is_counted() {
    for (name, late) in [(PAPER, false), (LIVE, true)] {
        let (setting, fake) = drive();
        sealed_on(&setting, &fake);
        let plain = Arc::new(WrittenMeanwhile {
            fake: fake.clone(),
            name,
            said: std::sync::Mutex::new(Some(b"written right then")),
        });

        let wiped = crate::wipe_behind(plain, &home_of(&setting, "dev_a"), key(), CLOUD).unwrap();

        assert_eq!((wiped.left, wiped.late), (1, late), "{name}");
        assert_eq!(in_the_clear(&fake), [name]);
        assert_eq!(read_at(&*fake, name), b"written right then");
    }
}

#[test]
fn a_sealed_file_that_no_key_could_have_made_stands_for_nothing() {
    for (name, late) in [(PAPER, false), (LIVE, true)] {
        let (setting, fake) = drive();
        sealed_on(&setting, &fake);
        put_at(&*fake, &format!("sealed/{name}"), b"cut");

        let wiped = wiped(&setting, &fake).unwrap();

        assert_eq!(wiped.late, late, "{name}");
        assert!(in_the_clear(&fake).contains(&name.to_string()));
    }
}

#[test]
fn a_copy_of_a_history_under_another_name_holds_nothing_back_but_itself() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    let now = reading_sealed(&setting, &fake, "dev_a", &one);
    now.edited(DOC, "# Plan\n\nescrito otra vez, después de cifrar\n");
    now.round(Way::Both);
    let copy = fake.conflict_copy(LIVE);

    let wiped = wiped(&setting, &fake).unwrap();

    assert_eq!((wiped.left, wiped.late), (1, false));
    assert!(in_the_clear(&fake).is_empty());
    assert!(fake.about(&copy).unwrap().is_some());
}

/// The paper went from here and from the sealed cloud, as a round leaves both once it is deleted for good.
fn paper_deleted_under_the_seal() -> (Setting, Arc<Fake>, PathBuf) {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    sealed_of(&fake).delete(PAPER, None).unwrap();
    let data = one.here.data.clone();
    std::fs::remove_file(data.join(PAPER)).unwrap();
    (setting, fake, data)
}

fn wiped_knowing(
    (setting, fake, data): &(Setting, Arc<Fake>, PathBuf),
    said: Option<&[&str]>,
) -> crate::Wiped {
    let said = || said.map(|said| said.iter().map(|one| one.to_string()).collect());
    crate::wipe_behind_knowing(
        fake.clone(),
        &home_of(setting, "dev_a"),
        key(),
        CLOUD,
        &crate::Deleted { data, said: &said },
    )
    .unwrap()
}

fn paper_stays(at: &(Setting, Arc<Fake>, PathBuf), said: Option<&[&str]>, why: &str) {
    let wiped = wiped_knowing(at, said);

    assert!(wiped.left > 0, "{why}: {wiped:?}");
    assert!(in_the_clear(&at.1).contains(&PAPER.to_string()), "{why}");
}

#[test]
fn a_document_deleted_under_the_seal_goes_with_the_plain_copy() {
    let at = paper_deleted_under_the_seal();

    let wiped = wiped_knowing(&at, Some(&[DOC]));

    assert_eq!((wiped.left, wiped.late), (0, false));
    assert!(in_the_clear(&at.1).is_empty());
}

#[test]
fn a_document_with_no_twin_stays_unless_the_history_says_it_was_deleted() {
    let at = paper_deleted_under_the_seal();
    paper_stays(&at, Some(&[]), "nothing was deleted");
    paper_stays(&at, Some(&["dev_a-0002"]), "another was");
    paper_stays(&at, Some(&["../docs/dev_a-0001"]), "a name of no document");
    paper_stays(&at, None, "the history cannot be trusted");
}

#[test]
fn a_document_still_here_stays_whatever_the_history_says() {
    let at = paper_deleted_under_the_seal();
    std::fs::write(at.2.join(PAPER), "brought back").unwrap();
    paper_stays(&at, Some(&[DOC]), "its file is here");
}

#[test]
fn a_computer_that_has_not_heard_all_the_sealed_history_deletes_no_document_by_it() {
    let at = paper_deleted_under_the_seal();
    let (sealed, other) = (sealed_of(&at.1), live_of(1, "brought it back\n"));
    for remote in [&*at.1 as &dyn Remote, &sealed] {
        put_at(remote, "store/dev_b/active.tisty", &other);
    }
    paper_stays(&at, Some(&[DOC]), "it just joined");

    let theirs = at.2.join("store/dev_b");
    std::fs::create_dir_all(&theirs).unwrap();
    std::fs::write(theirs.join("active.tisty"), &other[1..]).unwrap();
    paper_stays(&at, Some(&[DOC]), "it holds less of it");

    std::fs::write(theirs.join("active.tisty"), &other).unwrap();
    assert_eq!(wiped_knowing(&at, Some(&[DOC])).left, 0);
}

#[test]
fn a_live_segment_here_longer_but_older_than_the_sealed_one_does_not_hold_it() {
    let at = paper_deleted_under_the_seal();
    let (closed, newer) = (live_of(1, "closed\n"), live_of(3, "new\n"));
    let sealed = sealed_of(&at.1);
    for remote in [&*at.1 as &dyn Remote, &sealed] {
        put_at(remote, "store/dev_b/000001.tisty", &closed);
    }
    put_at(&sealed, "store/dev_b/active.tisty", &newer);
    let theirs = at.2.join("store/dev_b");
    std::fs::create_dir_all(&theirs).unwrap();
    std::fs::write(theirs.join("000001.tisty"), &closed).unwrap();
    let older = live_of(2, "a much longer story than the new one\n");
    std::fs::write(theirs.join("active.tisty"), &older).unwrap();
    paper_stays(&at, Some(&[DOC]), "it lacks the third segment");

    std::fs::write(theirs.join("000002.tisty"), &older).unwrap();
    std::fs::write(theirs.join("active.tisty"), &newer).unwrap();
    assert_eq!(wiped_knowing(&at, Some(&[DOC])).left, 0);
}

#[test]
fn an_attachment_with_no_twin_stays_though_its_document_goes() {
    let at = paper_deleted_under_the_seal();
    let picture = "attachments/foto-1a2b3c4d.png";
    put_at(&*at.1, picture, b"a picture");

    assert_eq!(wiped_knowing(&at, Some(&[DOC])).left, 1);
    assert_eq!(in_the_clear(&at.1), [picture]);
}

#[test]
fn an_attachment_deleted_since_the_seal_keeps_its_sealed_twin_so_the_plain_one_goes() {
    let (setting, fake) = drive();
    let one = written(&setting);
    let kept = one.kept("foto.png", b"a picture");
    one.store()
        .append(kept.told(tisty_core::attach::Via::Window))
        .unwrap();
    one.edited(DOC, &format!("# Plan\n\n![foto]({})\n", kept.at));
    one.round(Way::Both);
    to_the_end(&mut turned(&fake, &setting).unwrap());
    let two = reading_sealed(&setting, &fake, "dev_b", &one);
    two.round(Way::Both);
    two.carrier.brought(&two.here, &kept.at).unwrap();
    assert!(
        fake.about(&kept.at).unwrap().is_some(),
        "it went up in the clear"
    );
    assert!(two.held(&kept.at).is_some());

    std::fs::remove_file(two.here.data.join(&kept.at)).unwrap();
    two.edited(DOC, "# Plan\n");
    two.store()
        .append(Op::AttachRetire {
            d: kept.at.clone(),
            why: None,
        })
        .unwrap();
    two.round(Way::Both);
    two.round(Way::Both);

    assert!(sealed_of(&fake).about(&kept.at).unwrap().is_some());
    assert_eq!(wiped(&setting, &fake).unwrap().left, 0);
    assert!(in_the_clear(&fake).is_empty());
}

#[test]
fn an_attachment_left_on_its_old_shelf_goes_by_its_twin_in_the_flat_folder() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    let (shelved, other) = (
        "attachments/ab/foto-1a2b3c4d.png",
        "attachments/cd/acta-2b3c4d5e.pdf",
    );
    for name in [shelved, other] {
        put_at(&*fake, name, b"a picture");
    }
    put_at(&sealed_of(&fake), shelved, b"a picture");
    put_at(
        &sealed_of(&fake),
        "attachments/acta-2b3c4d5e.pdf",
        b"longer than a picture",
    );
    reading_sealed(&setting, &fake, "dev_b", &one).round(Way::Both);
    assert!(
        sealed_of(&fake).about(shelved).unwrap().is_none(),
        "a round moved it"
    );

    let wiped = wiped(&setting, &fake).unwrap();

    assert_eq!(wiped.left, 1);
    assert_eq!(in_the_clear(&fake), [other], "its twin has another size");
}

#[test]
fn a_document_deleted_stays_while_a_history_in_the_clear_or_a_sealed_one_leaves_a_doubt() {
    let at = paper_deleted_under_the_seal();
    put_at(&*at.1, "store/dev_b/active.tisty", &live_of(1, "late\n"));
    paper_stays(&at, Some(&[DOC]), "a computer wrote late");

    let at = paper_deleted_under_the_seal();
    put_at(&*at.1, "sealed/store/dev_b/active.tisty", b"cut");
    paper_stays(&at, Some(&[DOC]), "a sealed history is damaged");
}

#[test]
fn a_damaged_file_that_is_no_history_leaves_no_doubt_of_what_was_deleted() {
    let at = paper_deleted_under_the_seal();
    put_at(&*at.1, "sealed/docs/dev_a-0009.md", b"cut");

    assert_eq!(wiped_knowing(&at, Some(&[DOC])).left, 0);
}

#[test]
fn a_live_segment_that_does_not_open_holds_back_only_its_own_computer() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    let live = live_of(1, "a line\n");
    for remote in [&*fake as &dyn Remote, &sealed_of(&fake)] {
        put_at(remote, "store/dev_b/active.tisty", &live);
    }
    let broken = "sealed/store/dev_b/active.tisty";
    let mut said = read_at(&*fake, broken);
    *said.last_mut().unwrap() ^= 1;
    put_at(&*fake, broken, &said);

    let wiped = wiped(&setting, &fake).unwrap();

    assert_eq!((wiped.left, wiped.late), (1, true));
    assert_eq!(in_the_clear(&fake), ["store/dev_b/active.tisty"]);
}

// The way out where a person cannot reach the files of the cloud by hand.
#[test]
fn a_document_deleted_under_the_seal_leaves_the_clear_once_the_cloud_is_decrypted() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    sealed_of(&fake).delete(PAPER, None).unwrap();

    let kept = wiped(&setting, &fake).unwrap();
    assert_eq!((kept.left, kept.late), (1, false));
    assert_eq!(in_the_clear(&fake), [PAPER]);

    to_the_end(&mut turning_off(&fake, &setting).unwrap());

    assert!(fake.about(PAPER).unwrap().is_none());
    assert!(fake.about(LIVE).unwrap().is_some());
}

#[test]
fn a_wipe_of_the_plain_copy_cut_anywhere_goes_on_to_the_end_the_next_time() {
    for cut in 0..40 {
        let (setting, fake) = drive();
        sealed_on(&setting, &fake);
        let sealed = sealed_of(&fake);
        for remote in [&*fake as &dyn Remote, &sealed] {
            put_at(remote, "store/dev_b/000001.tisty", b"first\n");
            put_at(remote, "store/dev_b/000002.tisty", b"second one\n");
            put_at(
                remote,
                "store/dev_b/active.tisty",
                &live_of(3, "a live segment\n"),
            );
        }
        put_at(
            &sealed,
            "store/dev_b/active.tisty",
            &live_of(3, "a live segment\nthat grew\n"),
        );
        fake.fail_after(cut, Hitch::Unreachable(None, "cut".into()));
        let first = wiped(&setting, &fake);
        if first.is_ok() {
            assert!(cut > 5, "nothing was ever cut");
            return;
        }

        let again = wiped(&setting, &fake).unwrap();

        assert_eq!(
            (again.left, again.late),
            (0, false),
            "cut at {cut}: {first:?}"
        );
        assert!(in_the_clear(&fake).is_empty());
    }
    panic!("the wipe never ran whole");
}

#[test]
fn what_is_sealed_still_goes_only_where_its_twin_is_the_same_once_decrypted() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    to_the_end(&mut turning_off(&fake, &setting).unwrap());
    put_at(&*fake, PAPER, b"other words, of another length");

    let wiped = wiped(&setting, &fake).unwrap();

    assert_eq!((wiped.left, wiped.late), (1, false));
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
        tisty_sync::Sealing::Sealed(tisty_sync::SealedAs::of(CLOUD, 0))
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
        tisty_sync::Sealing::Sealed(tisty_sync::SealedAs::of(CLOUD, 0))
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
        tisty_sync::Sealing::Sealed(tisty_sync::SealedAs::of(CLOUD, 0))
    );
}

#[path = "cloud_wordless_test.rs"]
mod wordless;

#[path = "cloud_rekey_test.rs"]
mod rekey;

#[path = "cloud_left_sealed_test.rs"]
mod left;

#[test]
fn a_cloud_sealed_again_keeps_no_word_that_it_was_plain() {
    let (setting, fake) = drive();
    written(&setting);
    let from = setting.room.path().join("notice");
    std::fs::write(&from, b"{}").unwrap();
    fake.put("knock/unsealed.json", &from, Expect::Any).unwrap();

    to_the_end(&mut turned(&fake, &setting).unwrap());

    assert!(fake.about("knock/unsealed.json").unwrap().is_none());
    assert!(matches!(
        tisty_sync::sealing_in(&word(&fake)),
        tisty_sync::Sealing::Sealed(_)
    ));
}
