use super::turn::tests::{BOTH, OUT_ALONE, Room, in_file};
use super::*;

const QUICK: Pace = Pace {
    calm: Duration::from_millis(10),
    longest: Duration::from_millis(25),
    busy: Duration::from_millis(50),
    slowest: Duration::from_millis(500),
};

fn after(now: Instant, millis: u64) -> Instant {
    now + Duration::from_millis(millis)
}

#[test]
fn it_waits_for_calm_but_not_for_ever() {
    let now = Instant::now();
    let mut due = Due::began(now, &QUICK);
    due.done(now, &QUICK);
    due.woken(Wake::Stirred, now, &QUICK);
    assert_eq!(due.at, after(now, 10));
    due.woken(Wake::Stirred, after(now, 8), &QUICK);
    assert_eq!(due.at, after(now, 18));
    due.woken(Wake::Stirred, after(now, 17), &QUICK);
    due.woken(Wake::Stirred, after(now, 24), &QUICK);
    assert_eq!(due.at, after(now, 25), "a person who goes on typing");
}

#[test]
fn one_put_off_goes_whole_when_it_was_asked_whole() {
    let now = Instant::now();
    let mut due = Due::began(now, &QUICK);
    due.done(now, &QUICK);
    due.woken(Wake::Look, now, &QUICK);
    due.put_off(now, &QUICK);
    assert_eq!((due.at, due.goes_whole()), (after(now, 50), true));
}

#[test]
fn a_word_about_something_else_is_no_reason_to_go_whole_but_its_time_is() {
    let now = Instant::now();
    let mut due = Due::began(now, &QUICK);
    assert!(due.goes_whole(), "nobody said a word in all that time");
    due.woken(Wake::Stirred, now, &QUICK);
    assert!(!due.goes_whole());
    due.woken(Wake::Look, now, &QUICK);
    assert!(due.goes_whole());
    due.done(now, &QUICK);
    due.woken(Wake::Stirred, now, &QUICK);
    assert!(!due.goes_whole());
}

#[test]
fn only_the_files_of_a_mirror_and_the_way_to_them_are_heard() {
    let root = Path::new("home");
    let files = inside(
        root,
        vec![root.join("skills/one/SKILL.md"), root.join("a.md")],
    );
    let counts = |at: &str| leads(Path::new(at), &files);
    assert!(counts("a.md") && counts("skills") && counts("skills/one"));
    assert!(
        counts("A.md") && counts("Skills/ONE"),
        "as some disks write them"
    );
    let accented = [PathBuf::from("canci\u{f3}n.md")];
    assert!(leads(Path::new("cancio\u{301}n.md"), &accented));
    assert!(!counts("projects") && !counts("skills/two") && !counts("a.md.tmp"));
}

#[test]
fn whatever_is_in_a_folder_files_come_from_is_heard_but_what_is_hidden_or_halfway() {
    let open = [PathBuf::from("notes/in")];
    let counts = Counts {
        files: Vec::new(),
        open: open.into(),
    };
    let hears = |at: &str| counts.hears(Path::new(at));
    assert!(hears("notes") && hears("notes/in") && hears("Notes/IN/new.md"));
    assert!(hears("notes/in/deep/new.md"));
    assert!(!hears("other") && !hears("notes/out/new.md"));
    assert!(!hears("notes/in/.git/HEAD") && !hears("notes/in/new.md.tmp"));
}

#[test]
fn a_file_still_being_written_has_another_look_soon() {
    let session = Room::new(BOTH);
    let around = |round: &dyn Fn() -> Ran, goes: &mut dyn FnMut(&Around<'_>)| {
        goes(&Around {
            session: &session.session,
            pace: &QUICK,
            crosses: &Crossed::default,
            round,
            stands: &|_| (),
            noted: &|| (),
            shown: &|| (),
            asked: &Vec::new,
            moved: &|_| (),
            alone: &|_| None,
        });
    };
    let (says, _hears) = mpsc::channel();
    for soon in [true, false] {
        let round = move || {
            Ran::Done(Told {
                soon,
                ..Told::default()
            })
        };
        around(&round, &mut |around| {
            let mut going = Going::began(&QUICK);
            let began = Instant::now();
            going.turn(around, &says);
            let left = going.due.at - began;
            assert_eq!(left < QUICK.slowest / 2, soon, "{left:?}");
        });
    }
}

#[test]
fn a_folder_is_listened_to_only_while_a_mirror_goes_there() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let (says, hears) = mpsc::channel();
    let mut ears = Ears::default();
    ears.listen(
        [(root.clone(), vec![root.join("a.md")])].into(),
        Folders::new(),
        &says,
    );
    let heard = || hears.recv_timeout(Duration::from_secs(20));
    assert_eq!(heard(), Ok(Wake::Look), "what changed before it listened");
    ears.listen(
        [(root.clone(), vec![root.join("b.md")])].into(),
        Folders::new(),
        &says,
    );
    let counted = ears.0[&root].0.read().unwrap().files.clone();
    assert_eq!(counted, [Path::new("b.md")]);
    ears.listen(BTreeMap::new(), Folders::new(), &says);
    assert!(ears.0.is_empty());
}

// Where the system gives no notice of a folder it is looked at every half a minute, so this may take that long.
#[test]
fn a_file_of_a_mirror_written_outside_is_heard_and_another_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let (says, hears) = mpsc::channel();
    let mut ears = Ears::default();
    ears.listen(
        [(root.clone(), vec![root.join("a.md")])].into(),
        Folders::new(),
        &says,
    );
    let within = |seconds| hears.recv_timeout(Duration::from_secs(seconds));
    assert_eq!(
        within(20),
        Ok(Wake::Look),
        "what changed before it listened"
    );
    std::fs::write(root.join("other.md"), "x").unwrap();
    assert!(within(4).is_err());
    std::fs::write(root.join("a.md"), "x").unwrap();
    assert_eq!(within(60), Ok(Wake::Look));
}

#[test]
fn a_file_goes_both_ways_while_tisty_is_open_and_nobody_asks_for_it() {
    goes_both_ways(&Room::new(BOTH));
}

#[test]
fn a_mirror_its_plugin_asked_for_goes_both_ways_once_the_person_says_yes_and_nobody_calls_for_a_round()
 {
    for name in ["mirror.set", "mirror.list", "mirror.run", "mirror.pause"] {
        assert!(tisty_plugin::family::door(name).unwrap().ready, "{name}");
    }
    goes_both_ways(&Room::asked(BOTH));
}

#[test]
fn a_mirror_whose_plugin_turns_the_files_goes_both_ways_with_nobody_calling_for_a_round() {
    goes_both_ways_as(&Room::asked_shaped(), "One.log", &in_file);
}

fn goes_both_ways(room: &Room) {
    goes_both_ways_as(room, "One.md", &str::to_owned);
}

fn goes_both_ways_as(room: &Room, name: &str, says: &dyn Fn(&str) -> String) {
    let id = room.doc("# One\n\nFirst.\n");
    let pace = Pace {
        slowest: Duration::from_secs(120),
        ..QUICK
    };
    let around = Around {
        session: &room.session,
        pace: &pace,
        crosses: &Crossed::default,
        round: &|| room.goes(),
        stands: &|now| assert_eq!(now, None),
        noted: &|| (),
        shown: &|| (),
        asked: &Vec::new,
        moved: &|_| (),
        alone: &|_| None,
    };
    let (tells, hears) = mpsc::channel();
    let mut going = Going::began(&pace);
    let mut until = |there: &dyn Fn() -> bool| {
        let began = Instant::now();
        while !there() {
            assert!(going.on(&around, &hears, &tells));
        }
        // Later than that it would be its time that came, and not the file that was heard.
        assert!(began.elapsed() < Duration::from_secs(100));
    };
    tells.send(Wake::Stirred).unwrap();
    until(&|| room.says(name).is_some());

    room.types(id, "# One\n\nSecond.\n");
    tells.send(Wake::Stirred).unwrap();
    until(&|| room.says(name).unwrap() == says("# One\n\nSecond.\n"));

    room.writes(name, &says("# One\n\nThird.\n"));
    until(&|| room.body(id) == "# One\n\nThird.\n");
}

#[test]
fn what_cannot_take_over_is_tried_again_soon_and_told_only_once_it_was_too_long() {
    let whole = Room::new(OUT_ALONE);
    let none = crate::answers::agents_sync::tests::room();
    let none = Mutex::new(none.session);
    for session in [&whole.session, &none] {
        let crossed = std::cell::Cell::new(Crossed::Again);
        let told = std::cell::RefCell::new(None);
        let around = Around {
            session,
            pace: &QUICK,
            crosses: &|| crossed.get(),
            round: &|| Ran::Done(Told::default()),
            stands: &|now| drop(told.replace(now)),
            noted: &|| (),
            shown: &|| (),
            asked: &Vec::new,
            moved: &|_| (),
            alone: &|_| None,
        };
        let (says, _hears) = mpsc::channel();
        let mut going = Going::began(&QUICK);
        let mut turns = |now: Crossed| {
            crossed.set(now);
            going.due.whole = true;
            going.turn(&around, &says);
            going.due.at.saturating_duration_since(Instant::now())
        };
        assert!(turns(Crossed::Again) <= QUICK.busy);
        assert_eq!(told.take(), None);

        assert!(turns(Crossed::Stuck) > QUICK.busy);
        let agents = BTreeSet::from(["agents".to_owned()]);
        assert_eq!(told.take(), Some(Stands::Unready(agents.clone())));

        turns(Crossed::Denied);
        assert_eq!(told.take(), Some(Stands::Denied(agents.clone())));
        turns(Crossed::Anew);
        assert_eq!(told.take(), Some(Stands::Anew(agents)));

        turns(Crossed::Settled);
        assert_eq!(told.take(), None);
    }
}

#[test]
fn a_plugin_is_told_when_a_file_of_its_own_stands_another_way_and_not_each_round() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let told = std::cell::RefCell::new(Vec::new());
    let shown = std::cell::Cell::new(0);
    let around = Around {
        session: &room.session,
        pace: &QUICK,
        crosses: &Crossed::default,
        round: &|| room.goes(),
        stands: &|now| assert_eq!(now, None),
        noted: &|| (),
        shown: &|| shown.set(shown.get() + 1),
        asked: &Vec::new,
        moved: &|plugin| told.borrow_mut().push(plugin.to_owned()),
        alone: &|_| None,
    };
    let (says, _hears) = mpsc::channel();
    let mut going = Going::began(&QUICK);
    let mut turns = || {
        going.due.whole = true;
        going.turn(&around, &says);
        told.take().len()
    };

    assert_eq!(turns(), 1, "written");
    assert_eq!((turns(), turns()), (0, 0));
    room.writes("One.md", "# One\n\nMine.\n");
    assert_eq!(turns(), 1, "it waits, with nothing written");
    assert_eq!((turns(), turns()), (0, 0));
    std::thread::sleep(Duration::from_millis(20));
    room.writes("One.md", "# One\n\nMine again.\n");
    shown.set(0);
    assert_eq!(turns(), 1, "it still waits, and says something else");
    assert_eq!(turns(), 0);
    assert_eq!(shown.get(), 1, "the person looks again too, only then");
    room.writes("One.md", "# One\n\nFirst.\n");
    assert_eq!(turns(), 1, "it waits no more");
    assert_eq!(turns(), 0);
}

#[test]
fn who_asks_for_a_round_waits_for_no_calm_and_is_told_what_it_did() {
    let now = Instant::now();
    let mut due = Due::began(now, &QUICK);
    due.woken(Wake::Now, now, &QUICK);
    due.woken(Wake::Stirred, after(now, 1), &QUICK);
    assert!(due.at == now && due.goes_whole());

    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let asked = std::cell::RefCell::new(Vec::new());
    let busy = std::cell::Cell::new(false);
    let around = Around {
        session: &room.session,
        pace: &QUICK,
        crosses: &Crossed::default,
        round: &|| match busy.get() {
            true => Ran::Busy,
            false => room.goes(),
        },
        stands: &|now| assert_eq!(now, None),
        noted: &|| (),
        shown: &|| (),
        asked: &|| asked.take(),
        moved: &|_| (),
        alone: &|_| None,
    };
    let (says, _hears) = mpsc::channel();
    let mut going = Going::began(&QUICK);
    let mut runs = || {
        let (tells, told) = mpsc::channel();
        asked.borrow_mut().push(tells);
        going.due.woken(Wake::Now, Instant::now(), &QUICK);
        going.turn(&around, &says);
        waited(&told, Instant::now(), &|| false)
    };
    let acts = |told: Vec<Stood>| told.into_iter().map(|one| one.act).collect::<Vec<_>>();
    assert_eq!(acts(runs().unwrap()), [Act::Write]);
    assert_eq!(acts(runs().unwrap()), [Act::Rest]);
    busy.set(true);
    assert_eq!(runs().unwrap_err(), Refused::Busy, "another Tisty is at it");
}

#[test]
fn who_waits_for_a_round_stops_when_it_is_given_up_or_takes_too_long() {
    let (_tells, told) = mpsc::channel();
    let later = Instant::now() + Duration::from_secs(60);
    assert_eq!(waited(&told, later, &|| true), Err(Refused::Cancelled));
    assert_eq!(waited(&told, Instant::now(), &|| false), Err(Refused::Busy));
}

#[test]
fn asked_for_in_a_loop_it_does_no_more_than_one_and_another_plugin_is_not_kept_waiting() {
    let (mut ran, now) = (BTreeMap::new(), Instant::now());
    assert!(apart(&mut ran, "one", now));
    for millis in [0, 1, 500, 1_999] {
        assert!(!apart(&mut ran, "one", after(now, millis)));
    }
    assert!(apart(&mut ran, "two", after(now, 1)));
    assert!(apart(&mut ran, "one", after(now, 2_000)));

    // All who asked before it begins are told by the same round.
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let (asked, rounds) = (std::cell::RefCell::new(Vec::new()), std::cell::Cell::new(0));
    let around = Around {
        session: &room.session,
        pace: &QUICK,
        crosses: &Crossed::default,
        round: &|| {
            rounds.set(rounds.get() + 1);
            room.goes()
        },
        stands: &|now| assert_eq!(now, None),
        noted: &|| (),
        shown: &|| (),
        asked: &|| asked.take(),
        moved: &|_| (),
        alone: &|_| None,
    };
    let (says, hears) = mpsc::channel();
    let mut going = Going::began(&QUICK);
    let waiting: Vec<_> = (0..3)
        .map(|_| {
            let (tells, told) = mpsc::channel();
            asked.borrow_mut().push(tells);
            says.send(Wake::Now).unwrap();
            told
        })
        .collect();
    while rounds.get() == 0 {
        assert!(going.on(&around, &hears, &says));
    }
    for told in waiting {
        assert_eq!(told.try_recv().unwrap().len(), 1);
    }
    assert_eq!(rounds.get(), 1);
}

#[test]
fn who_asks_for_a_round_is_told_of_the_one_that_takes_what_its_plugin_turned() {
    let room = Room::asked_shaped();
    room.doc("# One\n\nFirst.\n");
    let asked = std::cell::RefCell::new(Vec::new());
    let restless = std::cell::Cell::new(false);
    let around = Around {
        session: &room.session,
        pace: &QUICK,
        crosses: &Crossed::default,
        round: &|| match (restless.get(), room.goes()) {
            (true, Ran::Done(told)) => Ran::Done(Told {
                again: true,
                ..told
            }),
            (_, ran) => ran,
        },
        stands: &|now| assert_eq!(now, None),
        noted: &|| (),
        shown: &|| (),
        asked: &|| asked.take(),
        moved: &|_| (),
        alone: &|_| None,
    };
    let (says, _hears) = mpsc::channel();
    let mut going = Going::began(&QUICK);
    going.due.whole = true;
    restless.set(true);
    going.turn(&around, &says);
    assert!(going.due.soon, "what was turned is taken at once");
    going.turn(&around, &says);
    assert!(!going.due.soon, "and then it waits for calm");
    restless.set(false);
    room.writes("One.log", &in_file("# One\n\nSecond.\n"));
    let mut asks = || {
        let (tells, told) = mpsc::channel();
        asked.borrow_mut().push(tells);
        going.due.whole = true;
        going.turn(&around, &says);
        assert!(told.try_recv().is_err(), "it is not told yet");
        assert!(going.due.soon && going.due.at <= Instant::now());
        going.turn(&around, &says);
        told.try_recv().unwrap()
    };
    assert!(matches!(asks()[0].act, Act::Bring));
    restless.set(true);
    assert!(
        matches!(asks()[0].act, Act::Rest),
        "and never kept waiting for good"
    );
}
