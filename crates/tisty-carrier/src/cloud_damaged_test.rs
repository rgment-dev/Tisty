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

const LAST: &str = "# Plan\n\nlo último, que solo tiene quien lo escribió\n";

impl Sharing {
    // The document and the attachment, as the sealed copy holds them, both changed by something else.
    fn spoil(&self) -> Vec<u8> {
        spoiled(&self.fake, &format!("sealed/{PAPER}"));
        spoiled(&self.fake, &format!("sealed/{}", self.held))
    }

    // The last text of the first computer goes up and spoils there before the second reads it.
    fn behind(&self) {
        let (one, two) = (self.on("dev_a", Some(0)), self.on("dev_b", Some(0)));
        one.edited(DOC, LAST);
        one.round(Way::Both);
        spoiled(&self.fake, &format!("sealed/{PAPER}"));
        let _ = two.carry(Way::Both, Holds::Everywhere);
        assert_eq!(two.doc(DOC).as_deref(), Some(EDITED));
    }

    fn begun(&self, remote: Arc<dyn Remote>, device: &str, off: bool) -> Result<Turning, Hitch> {
        let home = home_of(&self.setting, device);
        let begun = match off {
            true => Turning::begin(remote, &home, keyed(0), CLOUD, device, Turn::Off),
            false => rekeying(remote, &self.setting, device, 0),
        };
        Ok(begun?.knowing(self.on(device, None).lasts()))
    }

    fn turning(&self, device: &str, off: bool) -> Turning {
        self.begun(self.fake.clone(), device, off).unwrap()
    }

    fn ended(&self, device: &str, off: bool) {
        to_the_end(&mut self.turning(device, off));
    }

    // Whatever cuts it short, it is taken up again until it ends.
    fn driven(&self, remote: &Arc<Cutting>, off: bool, said: &str) {
        let home = home_of(&self.setting, "dev_a");
        for _ in 0..300 {
            let resumed = || {
                let left = Turning::left(&home)?;
                let turning = match left.turn == Turn::Rekey && !left.switched {
                    true => Turning::resume_rekey(remote.clone(), &home, (keyed(0), keyed(1))),
                    false => Turning::resume(remote.clone(), &home, keyed(left.turned)),
                };
                Some(turning?.knowing(self.on("dev_a", None).lasts()))
            };
            let begun = || self.begun(remote.clone(), "dev_a", off).ok();
            let Some(mut turning) = resumed().or_else(begun) else {
                continue;
            };
            while let Ok(stepped) = turning.step() {
                match stepped {
                    Stepped::Done => return,
                    Stepped::GaveUp => panic!("{said}: gave up on its own"),
                    _ => {}
                }
            }
        }
        panic!("{said}: never ended");
    }

    fn there(&self, off: bool) -> Arc<dyn Remote> {
        match off {
            true => self.fake.clone(),
            false => Arc::new(crate::Sealed::new(self.fake.clone(), keyed(1), CLOUD)),
        }
    }

    fn asides(&self, folder: &str) -> Vec<(String, Vec<u8>)> {
        names_under(&self.fake, "")
            .into_iter()
            .filter(|name| name.starts_with(&format!("{folder}/damaged/")))
            .map(|name| (name.clone(), body(&self.fake, &name)))
            .collect()
    }

    fn set_aside_in(&self, folder: &str, was: &[u8]) {
        let whole = vec![(format!("{folder}/damaged/0/{}", self.held), was.to_vec())];
        assert_eq!(self.asides(folder), whole);
    }

    fn still_damaged(&self, device: &str) -> Vec<String> {
        crate::still_damaged(&*self.fake, &home_of(&self.setting, device)).unwrap()
    }

    fn both_have_it_all(&self, off: bool, said: &str) {
        let turned = (!off).then_some(1);
        for device in ["dev_b", "dev_a", "dev_b"] {
            let desk = self.on(device, turned);
            desk.round(Way::Both);
            self.whole_on(&desk, said);
        }
        assert_eq!(self.still_damaged("dev_b"), Vec::<String>::new(), "{said}");
    }
}

fn aside_in(off: bool) -> &'static str {
    if off { "sealed" } else { "sealed.1" }
}

fn stopped(turning: &mut Turning) -> Hitch {
    for _ in 0..200 {
        if let Err(hitch) = turning.step() {
            return hitch;
        }
    }
    panic!("nothing stopped it");
}

fn not_here() -> Hitch {
    missing(&[DOC], None)
}

fn missing(files: &[&str], unread: Option<&str>) -> Hitch {
    let files = files.iter().map(|one| one.to_string()).collect();
    let unread = unread.map(|who| vec![who.to_string()]);
    Hitch::Barred(Trouble::DamagedPapers { files, unread })
}

#[test]
fn a_turn_puts_the_last_text_from_here_where_it_does_not_open_and_sets_the_attachment_aside() {
    for off in [false, true] {
        let at = sharing();
        assert_ne!(body(&at.fake, PAPER), EDITED.as_bytes());
        let was = at.spoil();
        let mut turning = at.turning("dev_a", off);

        to_the_end(&mut turning);

        assert_eq!((turning.damaged(), turning.unswept()), (1, 0), "off {off}");
        assert_eq!(read_there(&*at.there(off), PAPER), EDITED.as_bytes());
        at.set_aside_in(aside_in(off), &was);
        assert_eq!(at.still_damaged("dev_b"), [at.held.as_str()]);
        if !off {
            assert_eq!(names_under(&at.fake, "sealed"), [MARK_AT.to_string()]);
        }
        at.both_have_it_all(off, &format!("off {off}"));
        at.set_aside_in(aside_in(off), &was);
    }
}

#[test]
fn a_turn_stops_where_the_last_text_is_not_here_and_leaves_the_cloud_as_it_was() {
    for off in [false, true] {
        let at = sharing();
        at.behind();
        let before = names_under(&at.fake, "");
        let earlier = body(&at.fake, PAPER);
        let mut turning = at.turning("dev_b", off);

        assert_eq!(stopped(&mut turning), not_here(), "off {off}");
        assert_eq!(stopped(&mut turning), not_here(), "off {off}, again");

        assert_eq!(body(&at.fake, PAPER), earlier, "off {off}");
        let filled = names_under(&at.fake, "sealed.1");
        assert!(!filled.iter().any(|name| name.ends_with(PAPER)));
        assert!(turning.abort(|| Ok(())).unwrap());
        assert_eq!(body(&at.fake, PAPER), earlier, "off {off}");
        let sealed = |all: Vec<String>| -> Vec<String> {
            let ours = all.into_iter().filter(|name| name.starts_with("sealed"));
            ours.collect()
        };
        assert_eq!(sealed(names_under(&at.fake, "")), sealed(before));

        at.ended("dev_a", off);
        assert_eq!(read_there(&*at.there(off), PAPER), LAST.as_bytes());
        for device in ["dev_b", "dev_a", "dev_b"] {
            let desk = at.on(device, (!off).then_some(1));
            desk.round(Way::Both);
            assert_eq!(desk.doc(DOC).as_deref(), Some(LAST), "off {off}, {device}");
        }
    }
}

#[test]
fn a_turn_that_stops_names_every_document_at_once_and_has_copied_the_rest() {
    let at = sharing();
    let one = at.on("dev_a", Some(0));
    one.filed("dev_a-0002", "# Otro\n");
    one.round(Way::Both);
    at.on("dev_b", Some(0)).round(Way::Both);
    one.edited(DOC, LAST);
    one.edited("dev_a-0002", LAST);
    one.round(Way::Both);
    for id in [DOC, "dev_a-0002"] {
        spoiled(&at.fake, &format!("sealed/docs/{id}.md"));
    }
    let _ = at.on("dev_b", Some(0)).carry(Way::Both, Holds::Everywhere);
    let mut turning = at.turning("dev_b", false);

    assert_eq!(stopped(&mut turning), missing(&[DOC, "dev_a-0002"], None));

    let there = at.there(false);
    assert_eq!(read_there(&*there, &at.held), [7u8; 4_000]);
    assert!(
        !Turning::left(&home_of(&at.setting, "dev_b"))
            .unwrap()
            .closed
    );
}

#[test]
fn a_turn_goes_on_with_an_older_text_only_once_its_person_writes_in_it() {
    const TAKEN_UP: &str = "# Plan\n\nlo que quedó en el otro, y sigue de aquí\n";
    for off in [false, true] {
        let at = sharing();
        at.behind();
        let mut turning = at.turning("dev_b", off);
        assert_eq!(stopped(&mut turning), not_here());

        at.on("dev_b", None).edited(DOC, TAKEN_UP);
        to_the_end(&mut turning);

        assert_eq!(read_there(&*at.there(off), PAPER), TAKEN_UP.as_bytes());
    }
}

#[test]
fn a_turn_stops_while_some_history_up_there_was_not_read_here() {
    let at = sharing();
    let one = at.on("dev_a", Some(0));
    one.wrote("algo que el otro no ha leído");
    one.round(Way::Both);
    spoiled(&at.fake, &format!("sealed/{PAPER}"));
    let mut turning = at.turning("dev_b", false);

    assert_eq!(stopped(&mut turning), missing(&[DOC], Some("dev_a")));

    let _ = at.on("dev_b", Some(0)).carry(Way::Both, Holds::Everywhere);
    to_the_end(&mut turning);
    assert_eq!(read_there(&*at.there(false), PAPER), EDITED.as_bytes());
}

#[test]
fn a_text_the_history_does_not_tell_of_never_goes_in_its_place() {
    let at = sharing();
    spoiled(&at.fake, &format!("sealed/{PAPER}"));
    let here = at.on("dev_a", None);
    here.wrote_doc(DOC, "# Plan\n\na medio escribir\n");
    let mut turning = at.turning("dev_a", false);

    assert_eq!(stopped(&mut turning), not_here());

    here.wrote_doc(DOC, EDITED);
    to_the_end(&mut turning);
    assert_eq!(read_there(&*at.there(false), PAPER), EDITED.as_bytes());
}

#[test]
fn a_turn_that_knows_nothing_of_the_texts_here_stops_too() {
    let at = sharing();
    spoiled(&at.fake, &format!("sealed/{PAPER}"));
    let mut turning = rekeying(at.fake.clone(), &at.setting, "dev_a", 0).unwrap();

    assert_eq!(stopped(&mut turning), not_here());
}

#[test]
fn what_is_written_after_the_text_went_goes_too_before_the_place_switches() {
    for off in [false, true] {
        let at = sharing();
        spoiled(&at.fake, &format!("sealed/{PAPER}"));
        let mut turning = at.turning("dev_a", off);
        while turning.step().unwrap() != Stepped::Closed {}
        assert_eq!(read_there(&*at.there(off), PAPER), EDITED.as_bytes());

        at.on("dev_a", None).edited(DOC, LAST);
        to_the_end(&mut turning);

        assert_eq!(read_there(&*at.there(off), PAPER), LAST.as_bytes());
    }
}

#[test]
fn a_history_that_arrives_after_the_text_went_stops_the_turn_before_it_switches() {
    let at = sharing();
    spoiled(&at.fake, &format!("sealed/{PAPER}"));
    let mut turning = at.turning("dev_a", false);
    for _ in 0..200 {
        let there = names_under(&at.fake, "sealed.1");
        if there.iter().any(|name| name.ends_with(PAPER)) {
            break;
        }
        turning.step().unwrap();
    }
    let two = at.on("dev_b", Some(0));
    two.edited(DOC, LAST);
    let _ = two.carry(Way::Both, Holds::Everywhere);

    assert_eq!(stopped(&mut turning), missing(&[DOC], Some("dev_b")));
    let word = word(&at.fake);
    assert_eq!(tisty_sync::key_turn_in(&word), 0, "{word}");
}

#[test]
fn a_document_deleted_for_good_stops_nothing_and_leaves_no_text() {
    for off in [false, true] {
        let at = sharing();
        let raw = spoiled(&at.fake, &format!("sealed/{PAPER}"));
        let here = at.on("dev_a", None);
        let events = tisty_core::store::read_all(here.here.data.join(STORE)).unwrap();
        let state = tisty_core::State::replay(&events);
        let id = state.docs.values().find(|one| one.file == DOC).unwrap().id;
        here.store().append(Op::DocDelete { id }).unwrap();
        let expect = here.lasts();
        assert_eq!((expect.said)(DOC), Some(crate::Last::Deleted));

        at.ended("dev_a", off);

        let folder = aside_in(off);
        let whole = vec![(format!("{folder}/damaged/0/{PAPER}"), raw)];
        assert_eq!(at.asides(folder), whole);
        let left = at.there(off).fetch(PAPER, 0, &mut Vec::new());
        assert!(matches!(left, Err(Hitch::Missing(_))), "off {off}");
    }
}

#[test]
fn nothing_goes_or_is_set_aside_cut_short_on_the_way() {
    for off in [false, true] {
        let begun = || {
            let at = sharing();
            let was = at.spoil();
            let remote = Cutting::over(&at.fake);
            let turning = at.begun(remote.clone(), "dev_a", off).unwrap();
            (at, was, remote, turning)
        };
        let calls = {
            let (_at, _, remote, mut turning) = begun();
            let before = remote.calls();
            while turning.step().unwrap() != Stepped::Settled {}
            remote.calls() - before
        };
        for short in 0..calls {
            let (at, was, remote, mut turning) = begun();
            remote.ends_after(short, Goes::Short);
            let settled = (0..200).any(|_| matches!(turning.step(), Ok(Stepped::Settled)));

            assert!(settled, "{short}, off {off}");
            at.set_aside_in(aside_in(off), &was);
            let there = read_there(&*at.there(off), PAPER);
            assert_eq!(there, EDITED.as_bytes(), "{short}, off {off}");
        }
    }
}

#[test]
fn another_computer_that_ends_a_rekey_takes_nothing_set_aside() {
    let at = sharing();
    let was = at.spoil();
    let mut turning = at.turning("dev_a", false);
    while turning.step().unwrap() != Stepped::Switched {}
    drop(turning);

    let ended = finishing(at.fake.clone(), &at.setting, "dev_b", true).unwrap();

    assert!(ended.gone > 0);
    assert_eq!(ended.left, 0);
    at.set_aside_in("sealed.1", &was);
    let left = finishing(at.fake.clone(), &at.setting, "dev_b", false).unwrap();
    assert_eq!(left.left, 0, "what is set aside holds nothing back");
    to_the_end(&mut rekeying(at.fake.clone(), &at.setting, "dev_b", 1).unwrap());
    at.set_aside_in("sealed.1", &was);
    assert_eq!(at.still_damaged("dev_b"), [at.held.as_str()]);
}

#[test]
fn giving_up_leaves_what_does_not_open_where_it_was() {
    let at = sharing();
    at.spoil();
    let before = names_under(&at.fake, "");
    for off in [false, true] {
        let mut turning = at.turning("dev_a", off);
        while turning.step().unwrap() != Stepped::Settled {}
        assert_eq!(turning.damaged(), 1);
        assert_eq!(at.asides(aside_in(off)).len(), 1);

        assert!(turning.abort(|| Ok(())).unwrap());

        let now = names_under(&at.fake, "");
        let sealed = |all: &[String]| -> Vec<String> {
            let ours = all.iter().filter(|name| name.starts_with("sealed"));
            ours.cloned().collect()
        };
        assert_eq!(sealed(&now), sealed(&before), "off {off}");
    }
}

#[test]
fn a_seal_given_up_keeps_what_an_earlier_turn_set_aside() {
    let at = sharing();
    let was = at.spoil();
    at.ended("dev_a", true);
    let mut turning = turned(&at.fake, &at.setting).unwrap();
    turning.step().unwrap();

    assert!(turning.abort(|| Ok(())).unwrap());

    at.set_aside_in("sealed", &was);
}

#[test]
fn what_opens_again_before_the_place_switches_comes_along_and_is_not_set_aside() {
    let at = sharing();
    let held = format!("sealed/{}", at.held);
    let sound = body(&at.fake, &held);
    at.spoil();
    let mut turning = at.turning("dev_a", false);
    while turning.step().unwrap() != Stepped::Settled {}
    // Back to where it set things aside, as a cut there would leave it.
    let home = home_of(&at.setting, "dev_a");
    let journal = home.join("sealing.json");
    let said = std::fs::read_to_string(&journal).unwrap();
    std::fs::write(&journal, said.replace("\"settled\"", "\"closed\"")).unwrap();
    put_at(&*at.fake, &held, &sound);
    let keys = (keyed(0), keyed(1));
    let mut turning = Turning::resume_rekey(at.fake.clone(), &home, keys)
        .unwrap()
        .knowing(at.on("dev_a", None).lasts());

    to_the_end(&mut turning);

    assert_eq!(read_there(&*at.there(false), &at.held), [7u8; 4_000]);
    assert_eq!(turning.damaged(), 0);
    assert!(at.asides("sealed.1").is_empty());
    assert!(at.still_damaged("dev_b").is_empty());
}

#[test]
fn a_turn_past_what_does_not_open_cut_at_any_call_ends_the_same() {
    for off in [false, true] {
        let calls = {
            let at = sharing();
            at.spoil();
            let remote = Cutting::over(&at.fake);
            to_the_end(&mut at.begun(remote.clone(), "dev_a", off).unwrap());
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
                        let said = format!("cut {cut}, off {off}");
                        let at = sharing();
                        let was = at.spoil();
                        let remote = match off {
                            true => Cutting::over(&at.fake),
                            false => watching(&at.fake),
                        };
                        remote.cut_after(cut);

                        at.driven(&remote, off, &said);

                        at.set_aside_in(aside_in(off), &was);
                        let there = read_there(&*at.there(off), PAPER);
                        assert_eq!(there, EDITED.as_bytes(), "{said}");
                        let damaged = at.still_damaged("dev_b");
                        assert_eq!(damaged, [at.held.as_str()], "{said}");
                        if !off {
                            let left = names_under(&at.fake, "sealed");
                            assert_eq!(left, [MARK_AT.to_string()], "{said}");
                        }
                    }
                });
            }
        });
    }
}

fn with_files(at: &Sharing, many: usize) -> Vec<String> {
    let sealed = crate::Sealed::new(at.fake.clone(), keyed(0), CLOUD);
    (0..many)
        .map(|one| {
            let name = format!("{}/otra-{one:08x}.bin", tisty_sync::HELD);
            put_at(&sealed, &name, b"otra foto");
            name
        })
        .collect()
}

#[test]
fn more_than_twenty_that_do_not_open_stop_the_turn_and_nothing_is_set_aside() {
    for (many, stops) in [(19, false), (20, true)] {
        let at = sharing();
        let names = with_files(&at, 40);
        spoiled(&at.fake, &format!("sealed/{PAPER}"));
        for name in &names[..many] {
            spoiled(&at.fake, &format!("sealed/{name}"));
        }
        let mut turning = at.turning("dev_a", false);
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
    let names = with_files(&at, 14);
    at.spoil();
    for name in &names {
        spoiled(&at.fake, &format!("sealed/{name}"));
    }
    let mut turning = at.turning("dev_a", false);

    let hitch = stopped(&mut turning);

    assert_eq!(hitch, Hitch::Barred(Trouble::DamagedMany(CLOUD.into())));
    assert!(at.asides("sealed.1").is_empty());
}

#[test]
fn a_history_that_does_not_open_stops_the_turn_and_says_whose_it_is() {
    let at = sharing();
    let live = "sealed/store/dev_a/active.tisty";
    let was = spoiled(&at.fake, live);
    let mut turning = at.turning("dev_b", false);

    let hitch = stopped(&mut turning);

    assert_eq!(
        hitch,
        Hitch::Barred(Trouble::DamagedHistory("dev_a".into()))
    );
    assert_eq!(body(&at.fake, live), was);
}

#[test]
fn a_document_that_waits_for_a_history_that_does_not_open_says_it_is_the_history() {
    let at = sharing();
    spoiled(&at.fake, &format!("sealed/{PAPER}"));
    spoiled(&at.fake, "sealed/store/dev_a/active.tisty");
    let mut turning = at.turning("dev_b", false);

    assert_eq!(
        stopped(&mut turning),
        Hitch::Barred(Trouble::DamagedHistory("dev_a".into()))
    );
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
    for off in [false, true] {
        let at = sharing();
        at.spoil();
        at.ended("dev_a", off);
        left_behind(&at.fake);

        let desk = at.on("dev_b", (!off).then_some(1));
        desk.carrier.wipe().unwrap();

        let damaged = names_under(&at.fake, "");
        assert!(
            !damaged.iter().any(|name| name.contains("/damaged/")),
            "{damaged:?}"
        );
    }
}

impl Sharing {
    fn wiped_behind(&self) -> crate::Wiped {
        let home = home_of(&self.setting, "dev_a");
        crate::wipe_behind(self.fake.clone(), &home, key(), CLOUD).unwrap()
    }

    fn in_the_clear(&self) -> Vec<String> {
        in_the_clear(&self.fake)
    }

    // Sealed again with nothing wiped, so both copies hold the same.
    fn sealed_twice() -> Self {
        let at = sharing();
        to_the_end(&mut turning_off(&at.fake, &at.setting).unwrap());
        to_the_end(&mut turned(&at.fake, &at.setting).unwrap());
        assert_eq!(body(&at.fake, PAPER), EDITED.as_bytes());
        at
    }
}

#[test]
fn a_plain_copy_stays_while_its_sealed_twin_does_not_open() {
    let at = Sharing::sealed_twice();
    let sealed = crate::Sealed::new(at.fake.clone(), keyed(0), CLOUD);
    let closed = "store/dev_z/000001.tisty";
    put_at(&*at.fake, closed, b"a closed segment\n");
    put_at(&sealed, closed, b"a closed segment\n");
    let names = [at.held.as_str(), PAPER, closed];
    let sound = names.map(|name| body(&at.fake, &format!("sealed/{name}")));
    for name in names {
        spoiled(&at.fake, &format!("sealed/{name}"));
    }

    for _ in 0..2 {
        let wiped = at.wiped_behind();

        assert_eq!((wiped.left, wiped.late), (3, false));
        assert_eq!(at.in_the_clear(), names);
        assert_eq!(body(&at.fake, PAPER), EDITED.as_bytes());
        assert_eq!(body(&at.fake, &at.held), [7u8; 4_000]);
    }
    for (name, sound) in names.iter().zip(&sound) {
        put_at(&*at.fake, &format!("sealed/{name}"), sound);
    }
    let wiped = at.wiped_behind();
    assert_eq!((wiped.gone, wiped.left), (3, 0));
    assert!(at.in_the_clear().is_empty());
}

#[test]
fn a_wipe_cut_while_it_opens_the_twins_takes_nothing_it_could_not_open() {
    let at = Sharing::sealed_twice();
    at.spoil();
    let home = home_of(&at.setting, "dev_a");
    let plain: Vec<(String, Vec<u8>)> = at
        .in_the_clear()
        .into_iter()
        .map(|name| (name.clone(), body(&at.fake, &name)))
        .collect();
    let remote = Cutting::over(&at.fake);
    crate::wipe_behind(remote.clone(), &home, key(), CLOUD).unwrap();
    assert!(remote.calls() > plain.len());
    for cut in 0..remote.calls() {
        for how in [Goes::Cut, Goes::Short] {
            for (name, said) in &plain {
                put_at(&*at.fake, name, said);
            }
            let remote = Cutting::over(&at.fake);
            remote.ends_after(cut, how);

            let _ = crate::wipe_behind(remote, &home, key(), CLOUD);

            assert_eq!(body(&at.fake, PAPER), EDITED.as_bytes(), "{cut} {how:?}");
            assert_eq!(body(&at.fake, &at.held), [7u8; 4_000], "{cut} {how:?}");
            assert_eq!(at.wiped_behind().left, 2, "{cut} {how:?}");
        }
    }
}

#[test]
fn giving_up_the_turn_of_another_computer_keeps_the_plain_copy_of_what_does_not_open() {
    let at = Sharing::sealed_twice();
    let _theirs = turning_off(&at.fake, &at.setting).unwrap();
    at.spoil();
    let home = home_of(&at.setting, "dev_b");

    let given = Turning::orphaned(at.fake.clone(), &home, key(), CLOUD, 0, |_| Ok(()));

    assert_eq!(given.unwrap(), Some(Turn::Off));
    assert_eq!(at.in_the_clear(), [at.held.as_str(), PAPER]);
    assert_eq!(body(&at.fake, PAPER), EDITED.as_bytes());
}
