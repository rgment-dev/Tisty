use super::*;

const PAPER: &str = "docs/dev_a-0001.md";
const EDITED: &str = "# Plan\n\nlo que dice hoy\n";

struct Sharing {
    setting: Setting,
    fake: Arc<Fake>,
    held: String,
}

// Two computers on the first key, each with a document and an attachment both of them hold.
fn sharing() -> Sharing {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    let base = one;
    let one = reading_at(&setting, &fake, "dev_a", &base, 0);
    let two = reading_at(&setting, &fake, "dev_b", &one, 0);
    one.edited(DOC, EDITED);
    for other in 2..6 {
        one.filed(&format!("dev_a-000{other}"), "# Otro\n");
    }
    let kept = one.kept("foto.bin", &[7u8; 4_000]);
    one.store()
        .append(kept.told(tisty_core::attach::Via::Window))
        .unwrap();
    one.round(Way::Both);
    two.round(Way::Both);
    two.carrier
        .bring_home(
            &two.here,
            Round {
                way: Way::Pull,
                alive: &[],
                holds: Holds::Everywhere,
                saying: &mut |_| {},
            },
        )
        .unwrap();
    let held = names_under(&fake, "sealed")
        .into_iter()
        .filter_map(|name| name.strip_prefix("sealed/").map(str::to_string))
        .find(|name| name.starts_with(&format!("{}/", tisty_sync::HELD)))
        .unwrap();
    assert_eq!(two.doc(DOC).as_deref(), Some(EDITED));
    assert!(two.held(&held).is_some());
    Sharing {
        setting,
        fake,
        held,
    }
}

impl Sharing {
    fn on(&self, device: &str, turned: Option<u32>) -> Desk {
        let base = desk(&self.setting, device);
        let Some(turned) = turned else {
            return base;
        };
        let sealed = crate::Sealed::new(self.fake.clone(), keyed(turned), CLOUD);
        Desk {
            here: base.here,
            carrier: Arc::new(Cloud::over(
                Arc::new(sealed),
                home_of(&self.setting, device),
            )),
        }
    }

    fn whole_on(&self, desk: &Desk, said: &str) {
        assert_eq!(desk.doc(DOC).as_deref(), Some(EDITED), "{said}");
        assert_eq!(
            desk.held(&self.held).as_deref(),
            Some(&[7u8; 4_000][..]),
            "{said}"
        );
    }
}

fn read_there(remote: &dyn Remote, name: &str) -> Vec<u8> {
    let mut said = Vec::new();
    remote.fetch(name, 0, &mut said).unwrap();
    said
}

#[test]
fn a_name_missing_in_the_copy_a_computer_goes_on_with_is_never_taken_for_deleted() {
    for turned in [Some(1), None] {
        for first in ["dev_a", "dev_b"] {
            for older in [false, true] {
                let at = sharing();
                match turned {
                    Some(_) => rekeyed(&at.setting, &at.fake, 0),
                    None => to_the_end(&mut turning_off(&at.fake, &at.setting).unwrap()),
                }
                let folder = turned.map_or(String::new(), |turned| format!("sealed.{turned}/"));
                for name in [PAPER, &at.held] {
                    at.fake.delete(&format!("{folder}{name}"), None).unwrap();
                }
                if older {
                    for device in ["dev_a", "dev_b"] {
                        let index = home_of(&at.setting, device).join("index.json");
                        let said = std::fs::read_to_string(&index).unwrap();
                        assert!(said.contains("\"layout\":1"), "{said}");
                        std::fs::write(&index, said.replace("\"layout\":1", "\"layout\":0"))
                            .unwrap();
                    }
                }
                let said = format!("{turned:?}, {first} first, older mirror {older}");
                let second = if first == "dev_a" { "dev_b" } else { "dev_a" };

                for device in [first, second, first, second] {
                    let desk = at.on(device, turned);
                    desk.round(Way::Both);
                    at.whole_on(&desk, &format!("{said}, {device}"));
                }

                let there: Arc<dyn Remote> = match turned {
                    Some(turned) => {
                        Arc::new(crate::Sealed::new(at.fake.clone(), keyed(turned), CLOUD))
                    }
                    None => at.fake.clone(),
                };
                assert_eq!(read_there(&*there, PAPER), EDITED.as_bytes(), "{said}");
                assert_eq!(read_there(&*there, &at.held), [7u8; 4_000], "{said}");
            }
        }
    }
}

fn spoiled(fake: &Arc<Fake>, name: &str) -> Vec<u8> {
    let mut said = body(fake, name);
    let middle = said.len() / 2;
    said[middle] ^= 1;
    put_at(&**fake, name, &said);
    said
}

impl Sharing {
    // The document and the attachment, as the sealed copy holds them, both changed by something else.
    fn spoil(&self) -> [Vec<u8>; 2] {
        [PAPER, &self.held].map(|name| spoiled(&self.fake, &format!("sealed/{name}")))
    }

    fn asides(&self, folder: &str) -> Vec<(String, Vec<u8>)> {
        names_under(&self.fake, "")
            .into_iter()
            .filter(|name| name.starts_with(&format!("{folder}/damaged/0/")))
            .map(|name| (name.clone(), body(&self.fake, &name)))
            .collect()
    }

    fn set_aside_in(&self, folder: &str, was: &[Vec<u8>; 2]) {
        let [paper, held] = was.clone();
        let mut whole = vec![
            (format!("{folder}/damaged/0/{PAPER}"), paper),
            (format!("{folder}/damaged/0/{}", self.held), held),
        ];
        whole.sort();
        let mut there = self.asides(folder);
        there.sort();
        assert_eq!(there, whole);
    }

    // What the cloud in the clear was left with before it was sealed, which is older than what is under the seal.
    fn earlier(&self) -> Vec<u8> {
        let was = body(&self.fake, PAPER);
        assert_ne!(was, EDITED.as_bytes());
        was
    }

    fn earlier_kept(&self) -> Option<Vec<u8>> {
        let sealed = crate::Sealed::new(self.fake.clone(), keyed(0), CLOUD);
        let mut said = Vec::new();
        match sealed.fetch(&format!("damaged/earlier/{PAPER}"), 0, &mut said) {
            Ok(_) => Some(said),
            Err(Hitch::Missing(_)) => None,
            Err(other) => panic!("{other:?}"),
        }
    }

    fn still_damaged(&self, device: &str) -> Vec<String> {
        crate::still_damaged(&*self.fake, &home_of(&self.setting, device)).unwrap()
    }

    fn both_send_it_again(&self, turned: Option<u32>, said: &str) {
        for device in ["dev_b", "dev_a", "dev_b"] {
            let desk = self.on(device, turned);
            desk.round(Way::Both);
            self.whole_on(&desk, said);
        }
        assert_eq!(self.still_damaged("dev_b"), Vec::<String>::new(), "{said}");
    }
}

#[test]
fn a_rekey_goes_past_what_does_not_open_keeps_it_and_whoever_has_it_whole_sends_it_again() {
    let at = sharing();
    let was = at.spoil();
    let mut turning = switched_over(&at.setting, &at.fake);
    assert_eq!(turning.damaged(), 2);
    at.set_aside_in("sealed.1", &was);

    to_the_end(&mut turning);

    assert_eq!(turning.unswept(), 0);
    assert_eq!(names_under(&at.fake, "sealed"), [MARK_AT.to_string()]);
    at.set_aside_in("sealed.1", &was);
    assert_eq!(at.still_damaged("dev_b"), [at.held.as_str(), PAPER]);
    at.both_send_it_again(Some(1), "after the rekey");
    at.set_aside_in("sealed.1", &was);
}

#[test]
fn a_cloud_taken_to_the_clear_goes_past_what_does_not_open_and_keeps_it_too() {
    let at = sharing();
    let home = home_of(&at.setting, "dev_a");
    crate::wipe_behind(at.fake.clone(), &home, key(), CLOUD).unwrap();
    let was = at.spoil();

    to_the_end(&mut turning_off(&at.fake, &at.setting).unwrap());
    crate::wipe_behind(at.fake.clone(), &home, key(), CLOUD).unwrap();

    at.set_aside_in("sealed", &was);
    assert_eq!(at.still_damaged("dev_b"), [at.held.as_str(), PAPER]);
    at.both_send_it_again(None, "in the clear");

    to_the_end(&mut turned(&at.fake, &at.setting).unwrap());
    at.set_aside_in("sealed", &was);
}

#[test]
fn an_old_copy_in_the_clear_of_what_does_not_open_never_stands_for_it_and_is_kept_sealed() {
    let at = sharing();
    let earlier = at.earlier();
    at.spoil();

    to_the_end(&mut turning_off(&at.fake, &at.setting).unwrap());

    assert_eq!(at.earlier_kept().as_deref(), Some(&earlier[..]));
    assert_eq!(at.still_damaged("dev_b"), [at.held.as_str(), PAPER]);
    at.both_send_it_again(None, "in the clear");
    assert_eq!(body(&at.fake, PAPER), EDITED.as_bytes());

    to_the_end(&mut turned(&at.fake, &at.setting).unwrap());
    let home = home_of(&at.setting, "dev_a");
    crate::wipe_behind(at.fake.clone(), &home, key(), CLOUD).unwrap();
    assert_eq!(at.earlier_kept().as_deref(), Some(&earlier[..]));
    for name in names_under(&at.fake, "") {
        assert_ne!(body(&at.fake, &name), earlier, "{name} is in the clear");
    }
}

#[test]
fn a_turn_to_the_clear_that_stops_or_is_given_up_takes_no_older_text_away() {
    for many in [0, 21] {
        let at = sharing();
        let earlier = at.earlier();
        at.spoil();
        for name in &with_papers(&at, 40)[..many] {
            spoiled(&at.fake, &format!("sealed/{name}"));
        }
        let mut turning = turning_off(&at.fake, &at.setting).unwrap();
        match many {
            0 => {
                while turning.step().unwrap() != Stepped::Settled {}
                assert_eq!(at.earlier_kept().as_deref(), Some(&earlier[..]));
            }
            _ => {
                let hitch = stopped(&mut turning);
                assert_eq!(hitch, Hitch::Barred(Trouble::DamagedMany(CLOUD.into())));
                assert_eq!(body(&at.fake, PAPER), earlier);
            }
        }

        assert!(turning.abort(|| Ok(())).unwrap());

        assert_eq!(body(&at.fake, PAPER), earlier, "{many} more");
        assert_eq!(at.earlier_kept(), None, "{many} more");
    }
}

#[test]
fn what_only_the_turn_had_brought_to_the_clear_stays_sealed_when_it_is_given_up() {
    let at = sharing();
    let home = home_of(&at.setting, "dev_a");
    crate::wipe_behind(at.fake.clone(), &home, key(), CLOUD).unwrap();
    let mut turning = turning_off(&at.fake, &at.setting).unwrap();
    while turning.step().unwrap() != Stepped::Closed {}
    assert_eq!(body(&at.fake, PAPER), EDITED.as_bytes());
    at.spoil();
    while turning.step().unwrap() != Stepped::Settled {}

    assert!(turning.abort(|| Ok(())).unwrap());

    assert_eq!(at.earlier_kept().as_deref(), Some(EDITED.as_bytes()));
    let plain = names_under(&at.fake, "");
    assert!(!plain.iter().any(|name| name == PAPER), "{plain:?}");
}

#[test]
fn what_is_set_aside_is_never_a_copy_cut_short_on_the_way() {
    for off in [false, true] {
        let closed = || {
            let at = sharing();
            let earlier = at.earlier();
            let was = at.spoil();
            let remote = Cutting::over(&at.fake);
            let mut turning = match off {
                true => taken_to_the_clear(&remote, &at.setting).unwrap(),
                false => rekeying(remote.clone(), &at.setting, "dev_a", 0).unwrap(),
            };
            while turning.step().unwrap() != Stepped::Closed {}
            (at, earlier, was, remote, turning)
        };
        let calls = {
            let (_at, _, _, remote, mut turning) = closed();
            let before = remote.calls();
            while turning.step().unwrap() != Stepped::Settled {}
            remote.calls() - before
        };
        for short in 0..calls {
            let (at, earlier, was, remote, mut turning) = closed();
            remote.ends_after(short, Goes::Short);
            let settled = (0..60).any(|_| matches!(turning.step(), Ok(Stepped::Settled)));

            assert!(settled, "{short}, off {off}");
            at.set_aside_in(if off { "sealed" } else { "sealed.1" }, &was);
            let kept = at.earlier_kept();
            assert_eq!(kept.as_deref(), off.then_some(&earlier[..]), "{short}");
        }
    }
}

#[test]
fn another_computer_that_ends_a_rekey_takes_nothing_set_aside() {
    let at = sharing();
    let was = at.spoil();
    drop(switched_over(&at.setting, &at.fake));

    let ended = finishing(at.fake.clone(), &at.setting, "dev_b", true).unwrap();

    assert!(ended.gone > 0);
    assert_eq!(ended.left, 0);
    at.set_aside_in("sealed.1", &was);
    let left = finishing(at.fake.clone(), &at.setting, "dev_b", false).unwrap();
    assert_eq!(left.left, 0, "what is set aside holds nothing back");
    to_the_end(&mut rekeying(at.fake.clone(), &at.setting, "dev_b", 1).unwrap());
    at.set_aside_in("sealed.1", &was);
    assert_eq!(at.still_damaged("dev_b"), [at.held.as_str(), PAPER]);
}

#[test]
fn giving_up_leaves_what_does_not_open_where_it_was() {
    let at = sharing();
    at.spoil();
    let before = names_under(&at.fake, "");
    for off in [false, true] {
        let mut turning = match off {
            true => turning_off(&at.fake, &at.setting).unwrap(),
            false => rekeying(at.fake.clone(), &at.setting, "dev_a", 0).unwrap(),
        };
        while turning.step().unwrap() != Stepped::Settled {}
        assert_eq!(turning.damaged(), 2);
        let folder = if off { "sealed" } else { "sealed.1" };
        assert_eq!(at.asides(folder).len(), 2);

        assert!(turning.abort(|| Ok(())).unwrap());

        let now = names_under(&at.fake, "");
        let sealed = |all: &[String]| -> Vec<String> {
            let ours = all.iter().filter(|name| name.starts_with("sealed"));
            ours.cloned().collect()
        };
        assert_eq!(sealed(&now), sealed(&before), "off {off}");
        assert_eq!(body(&at.fake, PAPER), at.earlier(), "off {off}");
    }
}

#[test]
fn a_seal_given_up_keeps_what_an_earlier_turn_set_aside() {
    let at = sharing();
    let was = at.spoil();
    to_the_end(&mut turning_off(&at.fake, &at.setting).unwrap());
    let mut turning = turned(&at.fake, &at.setting).unwrap();
    turning.step().unwrap();

    assert!(turning.abort(|| Ok(())).unwrap());

    at.set_aside_in("sealed", &was);
}

#[test]
fn what_opens_again_before_the_place_switches_comes_along_and_is_not_set_aside() {
    let at = sharing();
    let sound = body(&at.fake, &format!("sealed/{PAPER}"));
    at.spoil();
    let mut turning = rekeying(at.fake.clone(), &at.setting, "dev_a", 0).unwrap();
    while turning.step().unwrap() != Stepped::Settled {}
    // Back to where it set things aside, as a cut there would leave it.
    let journal = home_of(&at.setting, "dev_a").join("sealing.json");
    let said = std::fs::read_to_string(&journal).unwrap();
    std::fs::write(&journal, said.replace("\"settled\"", "\"closed\"")).unwrap();
    put_at(&*at.fake, &format!("sealed/{PAPER}"), &sound);
    let home = home_of(&at.setting, "dev_a");
    let mut turning = Turning::resume_rekey(at.fake.clone(), &home, (keyed(0), keyed(1))).unwrap();

    to_the_end(&mut turning);

    let there = crate::Sealed::new(at.fake.clone(), keyed(1), CLOUD);
    assert_eq!(read_there(&there, PAPER), EDITED.as_bytes());
    assert_eq!(turning.damaged(), 1);
    assert_eq!(at.asides("sealed.1").len(), 1);
    assert_eq!(at.still_damaged("dev_b"), [at.held.as_str()]);
}

#[test]
fn a_turn_past_what_does_not_open_cut_at_any_call_keeps_it_all_the_same() {
    let calls = {
        let at = sharing();
        at.spoil();
        let remote = watching(&at.fake);
        to_the_end(&mut rekeying(remote.clone(), &at.setting, "dev_a", 0).unwrap());
        remote.calls()
    };
    assert!(calls > 0);
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|threads| {
        for _ in 0..4 {
            threads.spawn(|| {
                loop {
                    let cut = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if cut >= calls {
                        return;
                    }
                    let at = sharing();
                    let was = at.spoil();
                    let remote = watching(&at.fake);
                    remote.cut_after(cut);

                    driven(
                        &remote,
                        &at.setting,
                        None,
                        || rekeying(remote.clone(), &at.setting, "dev_a", 0),
                        (0, 1),
                        cut,
                    );

                    at.set_aside_in("sealed.1", &was);
                    assert_eq!(
                        names_under(&at.fake, "sealed"),
                        [MARK_AT.to_string()],
                        "cut {cut}"
                    );
                    let damaged = at.still_damaged("dev_b");
                    assert_eq!(damaged, [at.held.as_str(), PAPER], "cut {cut}");
                }
            });
        }
    });
}

#[test]
fn a_turn_to_the_clear_past_what_does_not_open_cut_at_any_call_keeps_it_all_the_same() {
    let calls = {
        let at = sharing();
        at.spoil();
        let remote = Cutting::over(&at.fake);
        to_the_end(&mut taken_to_the_clear(&remote, &at.setting).unwrap());
        remote.calls()
    };
    assert!(calls > 0);
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|threads| {
        for _ in 0..4 {
            threads.spawn(|| {
                loop {
                    let cut = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if cut >= calls {
                        return;
                    }
                    let at = sharing();
                    let earlier = at.earlier();
                    let was = at.spoil();
                    let remote = Cutting::over(&at.fake);
                    remote.cut_after(cut);

                    driven(
                        &remote,
                        &at.setting,
                        None,
                        || taken_to_the_clear(&remote, &at.setting),
                        (0, 0),
                        cut,
                    );

                    let said = tisty_sync::sealing_in(&word(&at.fake));
                    assert_eq!(said, tisty_sync::Sealing::Plain, "cut {cut}");
                    at.set_aside_in("sealed", &was);
                    assert_eq!(
                        at.earlier_kept().as_deref(),
                        Some(&earlier[..]),
                        "cut {cut}"
                    );
                    let damaged = at.still_damaged("dev_b");
                    assert_eq!(damaged, [at.held.as_str(), PAPER], "cut {cut}");
                }
            });
        }
    });
}

#[test]
fn a_turn_to_the_clear_given_up_and_cut_at_any_call_puts_the_older_text_back() {
    let settled = || {
        let at = sharing();
        let earlier = at.earlier();
        at.spoil();
        let remote = Cutting::over(&at.fake);
        let mut turning = taken_to_the_clear(&remote, &at.setting).unwrap();
        while turning.step().unwrap() != Stepped::Settled {}
        (at, earlier, remote, turning)
    };
    let calls = {
        let (_at, _, remote, turning) = settled();
        let before = remote.calls();
        assert!(turning.abort(|| Ok(())).unwrap());
        remote.calls() - before
    };
    assert!(calls > 0);
    for cut in 0..calls {
        let (at, earlier, remote, turning) = settled();
        remote.cut_after(cut);
        let _ = turning.abort(|| Ok(()));
        let home = home_of(&at.setting, "dev_a");
        while let Some(turning) = Turning::resume(remote.clone(), &home, keyed(0)) {
            turning.abort(|| Ok(())).unwrap();
        }

        assert_eq!(body(&at.fake, PAPER), earlier, "cut {cut}");
        assert_eq!(at.earlier_kept(), None, "cut {cut}");
    }
}

fn taken_to_the_clear(remote: &Arc<Cutting>, setting: &Setting) -> Result<Turning, Hitch> {
    let home = home_of(setting, "dev_a");
    Turning::begin(remote.clone(), &home, keyed(0), CLOUD, "dev_a", Turn::Off)
}

fn stopped(turning: &mut Turning) -> Hitch {
    for _ in 0..200 {
        if let Err(hitch) = turning.step() {
            return hitch;
        }
    }
    panic!("nothing stopped it");
}

fn with_papers(at: &Sharing, many: usize) -> Vec<String> {
    let sealed = crate::Sealed::new(at.fake.clone(), keyed(0), CLOUD);
    (0..many)
        .map(|one| {
            let name = format!("docs/dev_a-{:04}.md", one + 100);
            put_at(&sealed, &name, b"# Otro\n");
            name
        })
        .collect()
}

#[test]
fn more_than_twenty_that_do_not_open_stop_the_turn_and_nothing_is_set_aside() {
    for (many, stops) in [(20, false), (21, true)] {
        let at = sharing();
        let names = with_papers(&at, 40);
        for name in &names[..many] {
            spoiled(&at.fake, &format!("sealed/{name}"));
        }
        let mut turning = rekeying(at.fake.clone(), &at.setting, "dev_a", 0).unwrap();
        match stops {
            false => to_the_end(&mut turning),
            true => {
                let hitch = stopped(&mut turning);
                assert_eq!(hitch, Hitch::Barred(Trouble::DamagedMany(CLOUD.into())));
                assert!(at.asides("sealed.1").is_empty());
                assert!(turning.abort(|| Ok(())).unwrap());
            }
        }
    }
}

#[test]
fn more_than_half_of_a_small_cloud_that_does_not_open_stops_the_turn() {
    let at = sharing();
    let names = with_papers(&at, 12);
    at.spoil();
    for name in &names {
        spoiled(&at.fake, &format!("sealed/{name}"));
    }
    let mut turning = rekeying(at.fake.clone(), &at.setting, "dev_a", 0).unwrap();

    let hitch = stopped(&mut turning);

    assert_eq!(hitch, Hitch::Barred(Trouble::DamagedMany(CLOUD.into())));
    assert!(at.asides("sealed.1").is_empty());
}

#[test]
fn a_history_that_does_not_open_stops_the_turn_and_says_whose_it_is() {
    let at = sharing();
    let live = "sealed/store/dev_a/active.tisty";
    let was = spoiled(&at.fake, live);
    let mut turning = rekeying(at.fake.clone(), &at.setting, "dev_b", 0).unwrap();

    let hitch = stopped(&mut turning);

    assert_eq!(
        hitch,
        Hitch::Barred(Trouble::DamagedHistory("dev_a".into()))
    );
    assert_eq!(body(&at.fake, live), was);
}

#[test]
fn what_only_came_short_on_the_way_is_never_taken_for_damaged() {
    use crate::sealed::Opened;
    let at = sharing();
    let sealed = crate::Sealed::new(at.fake.clone(), keyed(0), CLOUD);
    let opened = || sealed.opened_from(PAPER, 0, &mut Vec::new());

    at.fake.truncate_next(1);
    assert!(matches!(opened(), Err(Hitch::Broke(_))));
    assert!(matches!(opened(), Ok(Opened::Whole(_))));
    at.spoil();
    assert!(matches!(opened(), Ok(Opened::Damaged(..))));
}

#[test]
fn a_cloud_that_is_emptied_keeps_nothing_that_was_set_aside() {
    for turned in [Some(1), None] {
        let at = sharing();
        at.spoil();
        match turned {
            Some(_) => rekeyed(&at.setting, &at.fake, 0),
            None => to_the_end(&mut turning_off(&at.fake, &at.setting).unwrap()),
        }
        left_behind(&at.fake);

        at.on("dev_b", turned).carrier.wipe().unwrap();

        let damaged = names_under(&at.fake, "");
        assert!(
            !damaged.iter().any(|name| name.contains("/damaged/")),
            "{damaged:?}"
        );
    }
}

const OLDER: &str = "# Plan\n\nlo que quedó en el otro\n";
const LAST: &str = "# Plan\n\nlo último, que solo tiene quien lo escribió\n";

impl Sharing {
    // The last text of the first computer goes up and spoils there before the second reads it.
    fn behind(&self, wrote_the_older: &str) {
        let (one, two) = (self.on("dev_a", Some(0)), self.on("dev_b", Some(0)));
        self.on(wrote_the_older, Some(0)).edited(DOC, OLDER);
        for desk in [&one, &two, &one, &two] {
            desk.round(Way::Both);
        }
        one.edited(DOC, LAST);
        one.round(Way::Both);
        spoiled(&self.fake, &format!("sealed/{PAPER}"));
        let _ = two.carry(Way::Both, Holds::Everywhere);
        assert_eq!(two.doc(DOC).as_deref(), Some(OLDER));
    }

    fn turned_to(&self, turned: Option<u32>) -> Arc<dyn Remote> {
        match turned {
            Some(turned) => {
                rekeyed(&self.setting, &self.fake, 0);
                Arc::new(crate::Sealed::new(self.fake.clone(), keyed(turned), CLOUD))
            }
            None => {
                to_the_end(&mut turning_off(&self.fake, &self.setting).unwrap());
                self.fake.clone()
            }
        }
    }
}

#[test]
fn a_last_text_nobody_has_is_told_until_someone_takes_up_an_older_one() {
    const TAKEN_UP: &str = "# Plan\n\nlo que quedó en el otro, y sigue de aquí\n";
    for turned in [Some(1), None] {
        for wrote_it in ["dev_a", "dev_b"] {
            let at = sharing();
            at.behind(wrote_it);
            let there = at.turned_to(turned);
            let said = format!("{turned:?}, {wrote_it} wrote the older");

            let two = at.on("dev_b", turned);
            for _ in 0..3 {
                assert_eq!(two.round(Way::Both).unanswered, [DOC], "{said}");
                assert_eq!(at.still_damaged("dev_b"), [PAPER], "{said}");
            }
            let three = at.on("dev_c", turned);
            three.vouches_for(&two);
            three.vouches_for(&at.on("dev_a", turned));
            two.vouches_for(&three);
            three.round(Way::Both);
            assert_eq!(three.doc(DOC), None, "{said}");
            assert_eq!(at.still_damaged("dev_c"), [PAPER], "{said}");

            two.edited(DOC, TAKEN_UP);
            two.round(Way::Both);
            three.round(Way::Both);

            assert!(at.still_damaged("dev_b").is_empty(), "{said}");
            assert_eq!(read_there(&*there, PAPER), TAKEN_UP.as_bytes(), "{said}");
            assert_eq!(three.doc(DOC).as_deref(), Some(TAKEN_UP), "{said}");
        }
    }
}

// An earlier release puts the text it wrote under any name it finds free.
#[test]
fn an_older_text_an_earlier_release_put_there_gives_way_to_the_last_one() {
    for turned in [Some(1), None] {
        let at = sharing();
        at.behind("dev_b");
        let there = at.turned_to(turned);
        put_at(&*there, PAPER, OLDER.as_bytes());

        for device in ["dev_a", "dev_b", "dev_a"] {
            at.on(device, turned).round(Way::Both);
        }

        assert_eq!(read_there(&*there, PAPER), LAST.as_bytes(), "{turned:?}");
        for device in ["dev_a", "dev_b"] {
            let desk = at.on(device, turned);
            assert_eq!(desk.doc(DOC).as_deref(), Some(LAST), "{turned:?}, {device}");
        }
    }
}

#[test]
fn a_place_that_set_nothing_aside_still_takes_an_older_text_where_none_stands() {
    let folder = settings()
        .into_iter()
        .find(|one| matches!(one.place, Place::Folder(_)))
        .unwrap();
    let (cloud, fake) = drive();
    for setting in [folder, cloud] {
        let who = &setting.name;
        let (one, two) = pair(&setting);
        one.filed(DOC, "# Plan\n");
        one.round(Way::Both);
        two.round(Way::Both);
        two.edited(DOC, OLDER);
        two.round(Way::Both);
        one.round(Way::Both);
        one.edited(DOC, LAST);
        one.round(Way::Both);
        two.round(Way::Pull);
        two.wrote_doc(DOC, OLDER);
        match &setting.place {
            Place::Folder(shared) => {
                std::fs::remove_file(shared.join(doc_name())).unwrap();
            }
            Place::Cloud(_) => fake.delete(&doc_name(), None).unwrap(),
        }

        let moved = two.round(Way::Both);

        assert!(moved.unanswered.is_empty(), "{who}: {moved:?}");
        let there = match &setting.place {
            Place::Folder(shared) => std::fs::read(shared.join(doc_name())).unwrap(),
            Place::Cloud(_) => body(&fake, &doc_name()),
        };
        assert_eq!(there, OLDER.as_bytes(), "{who}");
    }
}

// The history says the other wrote again, and the text it wrote never came down here.
#[test]
fn a_computer_left_with_an_older_text_never_puts_it_over_the_last_one() {
    for turned in [Some(1), None] {
        for wrote_it in ["dev_a", "dev_b"] {
            for first in ["dev_a", "dev_b"] {
                let at = sharing();
                at.behind(wrote_it);
                at.turned_to(turned);

                let said = format!("{turned:?}, {wrote_it} wrote the older, {first} first");
                let second = if first == "dev_a" { "dev_b" } else { "dev_a" };
                for device in [first, second, first, second, first] {
                    at.on(device, turned).round(Way::Both);
                }
                for device in ["dev_a", "dev_b"] {
                    let desk = at.on(device, turned);
                    assert_eq!(desk.doc(DOC).as_deref(), Some(LAST), "{said}, on {device}");
                }
            }
        }
    }
}
