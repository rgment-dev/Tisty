use proptest::prelude::*;
use tisty_core::Pen;

use super::*;

const LIVE: &str = "store/dev_a/active.tisty";

#[derive(Debug, Clone, Copy)]
enum Harm {
    Changed,
    Cut,
    Emptied,
    Foreign,
    OtherKey,
}

const HARMS: [Harm; 5] = [
    Harm::Changed,
    Harm::Cut,
    Harm::Emptied,
    Harm::Foreign,
    Harm::OtherKey,
];

fn harmed(fake: &Arc<Fake>, name: &str, how: Harm) {
    let at = format!("sealed/{name}");
    let mut said = body(fake, &at);
    match how {
        Harm::Changed => {
            let middle = said.len() / 2;
            said[middle] ^= 1;
        }
        Harm::Cut => said.truncate(said.len() / 2),
        Harm::Emptied => said.clear(),
        Harm::Foreign => said = b"<html>ocupado</html>".repeat(20),
        Harm::OtherKey => {
            let mut plain = Vec::new();
            sealed(fake, 0).fetch(name, 0, &mut plain).unwrap();
            let other = CloudKey::of(&Seed::from_bytes(&[9; 32]));
            said = tisty_share_proto::cloud::sealed(&other, CLOUD, name, &plain).unwrap();
        }
    }
    put_at(&**fake, &at, &said);
}

fn sealed(fake: &Arc<Fake>, turned: u32) -> crate::Sealed<Arc<Fake>> {
    crate::Sealed::new(fake.clone(), keyed(turned), CLOUD)
}

fn there(fake: &Arc<Fake>, name: &str) -> Vec<u8> {
    let mut said = Vec::new();
    sealed(fake, 0).fetch(name, 0, &mut said).unwrap();
    said
}

struct Three {
    setting: Setting,
    fake: Arc<Fake>,
    all: [Desk; 3],
}

impl Three {
    fn on((setting, fake): (Setting, Arc<Fake>)) -> Self {
        let base = sealed_on(&setting, &fake);
        let all =
            ["dev_a", "dev_b", "dev_c"].map(|device| reading_at(&setting, &fake, device, &base, 0));
        for one in &all {
            for other in &all {
                one.vouches_for(other);
            }
        }
        let three = Self { setting, fake, all };
        three.settled();
        three
    }

    fn drive() -> Self {
        Self::on(drive())
    }

    // Twice each, since what one sends the others only find on their next round.
    fn settled(&self) {
        for _ in 0..3 {
            for one in &self.all {
                one.round(Way::Both);
            }
        }
    }

    fn agree(&self, titles: &[&str]) {
        let mut titles = titles.to_vec();
        titles.sort_unstable();
        for one in &self.all {
            let said = &one.here.device;
            assert_eq!(one.titles(), titles, "{said}");
            assert_eq!(one.round(Way::Both).deferred, None, "{said} still waits");
        }
    }

    fn history_of(&self, device: &str) -> Vec<String> {
        names_under(&self.fake, &format!("sealed/store/{device}"))
            .into_iter()
            .map(|name| name["sealed/".len()..].to_string())
            .collect()
    }
}

#[test]
fn a_history_of_ours_damaged_in_the_cloud_goes_up_again_and_reaches_the_others() {
    for kind in 0..each_kind(|fake| fake).len() {
        for how in HARMS {
            for written in [true, false] {
                let three = Three::on(each_kind(|fake| fake).remove(kind));
                let [one, ..] = &three.all;
                harmed(&three.fake, LIVE, how);
                let mut said = vec!["antes de cifrar"];
                if written {
                    one.wrote("despues del daño");
                    said.push("despues del daño");
                }

                let healing = one.round(Way::Both);

                let at = format!("cloud {kind}, {how:?}, written {written}");
                assert_eq!(healing.deferred, None, "{at}");
                let mine = std::fs::read(one.here.data.join(LIVE)).unwrap();
                assert_eq!(there(&three.fake, LIVE), mine, "{at}");
                three.settled();
                three.agree(&said);
            }
        }
    }
}

// Enough to close a segment, which then is never written again.
fn wrote_past_a_segment(one: &Desk) {
    filled(&mut one.store(), 5_001);
}

fn filled(store: &mut Store, lines: usize) {
    let many = (0..lines)
        .map(|at| Op::TaskAdd {
            id: Ulid::generate(),
            d: TaskAdd::new(format!("de muchas {at:04}"), "a0"),
        })
        .collect();
    store.write_batch(many).unwrap();
}

#[test]
fn every_file_of_a_history_is_sent_again_and_a_computer_that_starts_over_still_can() {
    for starts_over in [false, true] {
        let three = Three::drive();
        let [one, two, _] = &three.all;
        wrote_past_a_segment(one);
        three.settled();
        let names = three.history_of("dev_a");
        assert!(
            names.iter().any(|name| name.ends_with("000001.tisty")),
            "{names:?}"
        );
        for name in &names {
            harmed(&three.fake, name, Harm::Changed);
        }
        if starts_over {
            std::fs::remove_dir_all(home_of(&three.setting, "dev_a")).unwrap();
        }

        one.round(Way::Both);

        for name in &names {
            there(&three.fake, name);
        }
        assert_eq!(one.round(Way::Both).deferred, None);
        two.round(Way::Both);
        assert_eq!(two.titles(), one.titles());
    }
}

#[test]
fn a_segment_closed_after_the_live_one_was_damaged_leaves_neither_behind() {
    let three = Three::drive();
    let [one, two, _] = &three.all;
    harmed(&three.fake, LIVE, Harm::Changed);
    wrote_past_a_segment(one);

    one.round(Way::Both);

    assert_eq!(one.round(Way::Both).deferred, None);
    two.round(Way::Both);
    assert_eq!(two.titles(), one.titles());
}

#[test]
fn only_the_computer_that_writes_a_history_sends_it_again() {
    let three = Three::drive();
    harmed(&three.fake, LIVE, Harm::Changed);
    let was = body(&three.fake, &format!("sealed/{LIVE}"));

    for one in &three.all[1..] {
        one.wrote("en otro equipo");
        assert!(one.round(Way::Both).deferred.is_some());
    }

    assert_eq!(body(&three.fake, &format!("sealed/{LIVE}")), was);
    three.settled();
    three.agree(&["antes de cifrar", "en otro equipo", "en otro equipo"]);
}

#[test]
fn a_file_that_comes_short_or_not_at_all_is_never_taken_for_damaged() {
    let hitches = [
        None,
        Some(Hitch::Broke("la conexion se corto".into())),
        Some(Hitch::Troubled("el proveedor fallo".into())),
    ];
    for hitch in hitches {
        for passing in 0..6 {
            let three = Three::drive();
            let at = format!("sealed/{LIVE}");
            let was = body(&three.fake, &at);
            put_at(&*three.fake, &at, &was);
            let puts = three.fake.counts().puts;
            match &hitch {
                None => three.fake.truncate_next(9),
                Some(hitch) => three.fake.fail_after(passing, hitch.clone()),
            }

            let _ = three.all[0].carry(Way::Both, Holds::Everywhere);

            assert_eq!(three.fake.counts().puts, puts, "{hitch:?}, {passing}");
            three.fake.truncate_next(0);
            for _ in 0..3 {
                let _ = three.all[0].carry(Way::Both, Holds::Everywhere);
            }
            three.settled();
            assert_eq!(body(&three.fake, &at), was);
            three.agree(&["antes de cifrar"]);
        }
    }
}

#[test]
fn with_a_key_that_opens_nothing_there_no_history_is_sent_again() {
    let three = Three::drive();
    let names: Vec<String> = names_under(&three.fake, "sealed")
        .into_iter()
        .filter(|name| name != MARK_AT)
        .map(|name| name["sealed/".len()..].to_string())
        .collect();
    for name in &names {
        harmed(&three.fake, name, Harm::OtherKey);
    }
    let puts = three.fake.counts().puts;

    let left = three.all[0].round(Way::Both).deferred;

    assert!(left.is_some());
    assert_eq!(three.fake.counts().puts, puts, "something was sent");
}

fn copied(from: &Path, to: &Path) {
    let _ = std::fs::remove_dir_all(to);
    std::fs::create_dir_all(to).unwrap();
    for one in std::fs::read_dir(from).unwrap().map(Result::unwrap) {
        let into = to.join(one.file_name());
        match one.path().is_dir() {
            true => copied(&one.path(), &into),
            false => std::fs::copy(one.path(), into).map(|_| ()).unwrap(),
        }
    }
}

#[test]
fn a_computer_put_back_from_an_old_copy_never_sends_less_than_the_cloud_had() {
    for with_its_mirror in [false, true] {
        let three = Three::drive();
        let [one, ..] = &three.all;
        let (home, aside) = (home_of(&three.setting, "dev_a"), three.setting.room.path());
        copied(&one.here.data, &aside.join("old-data"));
        copied(&home, &aside.join("old-home"));
        one.wrote("lo que la copia vieja no tiene");
        three.settled();
        copied(&aside.join("old-data"), &one.here.data);
        if with_its_mirror {
            copied(&aside.join("old-home"), &home);
        }
        harmed(&three.fake, LIVE, Harm::Changed);
        let puts = three.fake.counts().puts;

        let left = one.round(Way::Both).deferred;

        match with_its_mirror {
            true => {
                assert!(left.is_some());
                assert_eq!(three.fake.counts().puts, puts, "something was sent");
                let fetches = three.fake.counts().fetches;
                one.round(Way::Both);
                assert_eq!(three.fake.counts().fetches, fetches + 1, "read for nothing");
            }
            false => {
                three.settled();
                three.agree(&["antes de cifrar", "lo que la copia vieja no tiene"]);
            }
        }
    }
}

#[test]
fn what_does_not_hand_our_history_over_never_sends_an_older_mirror_of_it() {
    for pulling in [true, false] {
        let three = Three::drive();
        let [one, ..] = &three.all;
        let (home, aside) = (home_of(&three.setting, "dev_a"), three.setting.room.path());
        copied(&home, &aside.join("old-home"));
        one.wrote("lo que el espejo viejo no tiene");
        three.settled();
        copied(&aside.join("old-home"), &home);
        one.wrote("lo que nadie tiene aun");
        harmed(&three.fake, LIVE, Harm::Changed);
        let was = body(&three.fake, &format!("sealed/{LIVE}"));

        match pulling {
            true => {
                one.round(Way::Pull);
            }
            false => {
                one.carrier
                    .let_go(&one.here, u64::MAX, &|_| false, &mut |_| true)
                    .unwrap();
            }
        }

        assert!(body(&three.fake, &format!("sealed/{LIVE}")) == was);
        three.settled();
        three.agree(&[
            "antes de cifrar",
            "lo que el espejo viejo no tiene",
            "lo que nadie tiene aun",
        ]);
    }
}

#[test]
fn a_round_that_stopped_before_handing_over_leaves_nothing_for_another_to_send() {
    let three = Three::drive();
    let [one, ..] = &three.all;
    let (home, aside) = (home_of(&three.setting, "dev_a"), three.setting.room.path());
    copied(&home, &aside.join("old-home"));
    one.wrote("lo que el espejo viejo no tiene");
    three.settled();
    copied(&aside.join("old-home"), &home);
    one.wrote("lo que nadie tiene aun");
    harmed(&three.fake, LIVE, Harm::Changed);
    let was = body(&three.fake, &format!("sealed/{LIVE}"));
    let id = one.here.data.join(STORE).join(tisty_sync::MARKER);
    let said = std::fs::read(&id).unwrap();
    std::fs::write(&id, "01ARZ3NDEKTSV4RRFFQ69G5FAV").unwrap();

    let stopped = one.carry(Way::Both, Holds::Everywhere);

    std::fs::write(&id, said).unwrap();
    assert!(stopped.is_err(), "{stopped:?}");
    one.carrier
        .let_go(&one.here, u64::MAX, &|_| false, &mut |_| true)
        .unwrap();
    assert!(body(&three.fake, &format!("sealed/{LIVE}")) == was);
    three.settled();
    three.agree(&[
        "antes de cifrar",
        "lo que el espejo viejo no tiene",
        "lo que nadie tiene aun",
    ]);
}

#[test]
fn whoever_holds_more_of_a_history_sends_it_after_a_shorter_one_went_up() {
    let three = Three::drive();
    let [one, two, _] = &three.all;
    let (home, aside) = (home_of(&three.setting, "dev_a"), three.setting.room.path());
    copied(&one.here.data, &aside.join("old-data"));
    copied(&home, &aside.join("old-home"));
    one.wrote("lo que la copia vieja no tiene");
    three.settled();
    copied(&aside.join("old-data"), &one.here.data);
    copied(&aside.join("old-home"), &home);
    harmed(&three.fake, LIVE, Harm::Cut);

    one.round(Way::Both);
    two.round(Way::Both);

    three.settled();
    three.agree(&["antes de cifrar", "lo que la copia vieja no tiene"]);
}

#[test]
fn two_that_answer_to_one_name_never_write_over_each_other() {
    let three = Three::drive();
    let [one, ..] = &three.all;
    let twin = Desk {
        here: Here {
            data: three.setting.room.path().join("twin"),
            ..one.here.clone()
        },
        carrier: Arc::new(Cloud::over(
            Arc::new(sealed(&three.fake, 0)),
            home_of(&three.setting, "twin"),
        )),
    };
    copied(&one.here.data, &twin.here.data);
    copied(
        &home_of(&three.setting, "dev_a"),
        &home_of(&three.setting, "twin"),
    );
    harmed(&three.fake, LIVE, Harm::Changed);
    let (other, room) = (three.fake.clone(), three.setting.room.path().to_path_buf());
    let theirs = std::fs::read(twin.here.data.join(LIVE)).unwrap();
    three.fake.in_the_gap(&format!("sealed/{LIVE}"), move || {
        let at = room.join("theirs");
        std::fs::write(&at, theirs).unwrap();
        sealed(&other, 0).put(LIVE, &at, Expect::Any).unwrap();
    });

    one.round(Way::Both);
    let first = there(&three.fake, LIVE);
    twin.round(Way::Both);

    assert_eq!(there(&three.fake, LIVE), first);
    three.settled();
    three.agree(&["antes de cifrar"]);
}

const ROBOT: &str = "dev_robot";

fn of_robot(one: &Desk) -> Store {
    let robot = Desk {
        here: Here {
            device: ROBOT.into(),
            ..one.here.clone()
        },
        carrier: one.carrier.clone(),
    };
    robot.store()
}

fn with_a_robot(three: &Three) -> Desk {
    let mut one = desk(&three.setting, "dev_a");
    one.carrier = three.all[0].carrier.clone();
    one.here.agent = Some(ROBOT.into());
    of_robot(&one).append(titled("de un asistente")).unwrap();
    one.round(Way::Both);
    one
}

fn titled(title: &str) -> Op {
    Op::TaskAdd {
        id: Ulid::generate(),
        d: TaskAdd::new(title, "a0"),
    }
}

#[derive(Debug, Clone, Copy)]
enum Since {
    Nothing,
    AShortRound,
    AMirrorFromNothing,
}

#[test]
fn whatever_was_written_since_the_damage_never_keeps_it_from_going_up_again() {
    for who in ["dev_a", ROBOT] {
        for closes in [false, true] {
            for since in [
                Since::Nothing,
                Since::AShortRound,
                Since::AMirrorFromNothing,
            ] {
                let three = Three::drive();
                let one = with_a_robot(&three);
                let mut store = match who {
                    ROBOT => of_robot(&one),
                    _ => one.store(),
                };
                // Longer than what follows the closing, so the live one alone never reaches as far.
                filled(&mut store, 300);
                one.round(Way::Both);
                harmed(
                    &three.fake,
                    &format!("store/{who}/active.tisty"),
                    Harm::Changed,
                );
                match closes {
                    true => filled(&mut store, 4_720),
                    false => store
                        .append(titled("despues del daño"))
                        .map(|_| ())
                        .unwrap(),
                }
                drop(store);
                let closed = format!("store/{who}/000001.tisty");
                assert_eq!(one.here.data.join(closed).exists(), closes, "{who}");
                match since {
                    Since::Nothing => {}
                    Since::AShortRound => {
                        three.fake.truncate_next(99);
                        assert!(one.round(Way::Both).deferred.is_some());
                        three.fake.truncate_next(0);
                    }
                    Since::AMirrorFromNothing => {
                        std::fs::remove_dir_all(home_of(&three.setting, "dev_a")).unwrap();
                    }
                }

                let left = one.round(Way::Both).deferred;

                let at = format!("{who}, closes {closes}, {since:?}");
                assert_eq!(left, None, "{at}");
                let mine = one.here.data.join(STORE).join(who);
                for segment in tisty_core::store::segments_in(&mine).unwrap() {
                    let leaf = segment.file_name().unwrap().to_str().unwrap().to_string();
                    let up = there(&three.fake, &format!("store/{who}/{leaf}"));
                    assert!(up == std::fs::read(&segment).unwrap(), "{at}, {leaf}");
                }
                assert_eq!(one.round(Way::Both).deferred, None, "{at}");
            }
        }
    }
}

#[test]
fn a_closed_segment_of_the_agents_goes_up_again_though_the_mirror_started_over() {
    let three = Three::drive();
    let one = with_a_robot(&three);
    filled(&mut of_robot(&one), 5_001);
    one.round(Way::Both);
    let closed = format!("store/{ROBOT}/000001.tisty");
    let was = there(&three.fake, &closed);
    harmed(&three.fake, &closed, Harm::Changed);
    std::fs::remove_dir_all(home_of(&three.setting, "dev_a")).unwrap();

    assert_eq!(one.round(Way::Both).deferred, None);

    assert!(there(&three.fake, &closed) == was);
    assert_eq!(one.round(Way::Both).deferred, None);
}

#[test]
fn a_computer_alone_with_a_single_file_there_sends_it_again() {
    let (setting, fake) = drive();
    let plain = desk(&setting, "dev_a");
    plain.wrote("sin ningun documento");
    plain.round(Way::Both);
    to_the_end(&mut turned(&fake, &setting).unwrap());
    let one = Desk {
        here: plain.here.clone(),
        carrier: Arc::new(Cloud::over(
            Arc::new(sealed(&fake, 0)),
            home_of(&setting, "dev_a"),
        )),
    };
    one.round(Way::Both);
    let sealed: Vec<String> = names_under(&fake, "sealed")
        .into_iter()
        .filter(|name| name != MARK_AT)
        .collect();
    assert_eq!(sealed, [format!("sealed/{LIVE}")]);
    harmed(&fake, LIVE, Harm::Changed);

    assert_eq!(one.round(Way::Both).deferred, None);

    assert_eq!(
        there(&fake, LIVE),
        std::fs::read(one.here.data.join(LIVE)).unwrap()
    );
}

#[test]
fn a_history_broken_or_missing_a_segment_here_is_never_sent_over_the_damaged_one() {
    for lost in [false, true] {
        let three = Three::drive();
        let [one, ..] = &three.all;
        wrote_past_a_segment(one);
        three.settled();
        harmed(&three.fake, LIVE, Harm::Cut);
        let was = body(&three.fake, &format!("sealed/{LIVE}"));
        let closed = one.here.data.join("store/dev_a/000001.tisty");
        match lost {
            true => std::fs::remove_file(&closed).unwrap(),
            false => {
                let said = std::fs::read(&closed).unwrap();
                std::fs::write(&closed, &said[..said.len() / 2]).unwrap();
            }
        }
        std::fs::remove_dir_all(home_of(&three.setting, "dev_a")).unwrap();

        let _ = one.carry(Way::Both, Holds::Everywhere);

        assert!(
            body(&three.fake, &format!("sealed/{LIVE}")) == was,
            "lost {lost}"
        );
    }
}

#[test]
fn a_damaged_file_cut_short_never_hides_that_more_was_sent_than_there_is_here() {
    let three = Three::drive();
    let [one, ..] = &three.all;
    let aside = three.setting.room.path().join("old-data");
    copied(&one.here.data, &aside);
    one.wrote("lo que la copia vieja no tiene");
    three.settled();
    copied(&aside, &one.here.data);
    let mirrored = home_of(&three.setting, "dev_a").join("tree").join(LIVE);
    let said = std::fs::read(&mirrored).unwrap();
    std::fs::write(&mirrored, &said[..said.len() / 3]).unwrap();
    harmed(&three.fake, LIVE, Harm::Cut);
    let was = body(&three.fake, &format!("sealed/{LIVE}"));

    let _ = one.carry(Way::Both, Holds::Everywhere);

    assert!(body(&three.fake, &format!("sealed/{LIVE}")) == was);
}

#[test]
fn a_history_that_does_not_read_whole_here_is_never_chosen() {
    use crate::cloud::{healing::ours_sent_again, index::Index};
    for broken in [false, true] {
        let three = Three::drive();
        let [one, ..] = &three.all;
        wrote_past_a_segment(one);
        three.settled();
        harmed(&three.fake, LIVE, Harm::Changed);
        if broken {
            let closed = one.here.data.join("store/dev_a/000001.tisty");
            let said = std::fs::read(&closed).unwrap();
            std::fs::write(&closed, &said[..said.len() / 2]).unwrap();
        }
        let remote = sealed(&three.fake, 0);
        let mut index = Index::default();
        let owed = remote.about(LIVE).unwrap().unwrap();
        index.owed.insert(LIVE.into(), owed);
        let tree = three.setting.room.path().join("tree");

        let healing = ours_sent_again(&remote, &tree, &mut index, &one.here);

        assert_eq!(healing.is_empty(), broken);
    }
}

#[test]
fn what_only_the_mirror_still_holds_is_never_written_over() {
    let three = Three::drive();
    let [one, ..] = &three.all;
    let at = format!("sealed/{LIVE}");
    let mut longer = body(&three.fake, &at);
    longer.extend([7; 40]);
    put_at(&*three.fake, &at, &longer);
    one.wrote("la que tiene la copia");
    let aside = three.setting.room.path().join("old-data");
    copied(&one.here.data, &aside);
    one.wrote("la que solo queda en el espejo");
    three.fake.truncate_next(99);
    assert!(one.round(Way::Both).deferred.is_some());
    three.fake.truncate_next(0);
    copied(&aside, &one.here.data);

    three.settled();

    three.agree(&[
        "antes de cifrar",
        "la que solo queda en el espejo",
        "la que tiene la copia",
    ]);
}

#[test]
fn a_live_segment_from_before_the_last_one_closed_is_never_taken_for_what_was_damaged() {
    for with_its_mirror in [false, true] {
        let three = Three::drive();
        let [one, ..] = &three.all;
        let (home, aside) = (home_of(&three.setting, "dev_a"), three.setting.room.path());
        let few = (0..200).map(|at| titled(&format!("antes {at}"))).collect();
        one.store().write_batch(few).unwrap();
        one.round(Way::Both);
        copied(&one.here.data, &aside.join("old-data"));
        copied(&home, &aside.join("old-home"));
        // Closes the segment with fewer lines after it than the old copy holds.
        let more = (0..4_850)
            .map(|at| titled(&format!("luego {at:04}")))
            .collect();
        one.store().write_batch(more).unwrap();
        three.settled();
        harmed(&three.fake, LIVE, Harm::Changed);
        let was = body(&three.fake, &format!("sealed/{LIVE}"));
        copied(&aside.join("old-data"), &one.here.data);
        match with_its_mirror {
            true => copied(&aside.join("old-home"), &home),
            false => std::fs::remove_dir_all(&home).unwrap(),
        }
        assert!(one.here.data.join(LIVE).metadata().unwrap().len() > was.len() as u64);

        for round in 0..4 {
            let _ = one.carry(Way::Both, Holds::Everywhere);

            let now = body(&three.fake, &format!("sealed/{LIVE}"));
            assert!(now == was, "mirror {with_its_mirror}, round {round}");
        }
    }
}

#[test]
fn a_change_of_key_stopped_by_a_damaged_history_goes_on_once_its_computer_went_round() {
    let three = Three::drive();
    harmed(&three.fake, LIVE, Harm::Changed);
    let mut turning = rekeying(three.fake.clone(), &three.setting, "dev_b", 0).unwrap();
    let stopped = (0..200).find_map(|_| turning.step().err());
    assert!(stopped.is_some());

    assert_eq!(three.all[0].round(Way::Both).deferred, None);
    to_the_end(&mut turning);

    opens_only_with(&three.fake, 1);
}

#[derive(Debug, Clone, Copy)]
enum Step {
    Wrote(usize),
    Round(usize),
    Harmed(usize, usize, usize),
    Short(usize),
    StartedOver(usize),
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let who = || 0usize..3;
    prop::collection::vec(
        prop_oneof![
            3 => who().prop_map(Step::Wrote),
            5 => who().prop_map(Step::Round),
            3 => (who(), 0usize..8, 0..HARMS.len()).prop_map(|(at, file, how)| Step::Harmed(at, file, how)),
            1 => (1usize..6).prop_map(Step::Short),
            1 => who().prop_map(Step::StartedOver),
        ],
        1..24,
    )
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    #[test]
    fn whatever_is_damaged_and_whenever_nothing_written_is_lost_and_nobody_waits(steps in steps()) {
        let three = Three::drive();
        let mut titles = vec!["antes de cifrar".to_string()];
        for (at, step) in steps.into_iter().enumerate() {
            match step {
                Step::Wrote(who) => {
                    let title = format!("escrita {at:02}");
                    three.all[who].wrote(&title);
                    titles.push(title);
                }
                Step::Round(who) => {
                    let _ = three.all[who].carry(Way::Both, Holds::Everywhere);
                }
                Step::Harmed(who, file, how) => {
                    let names = three.history_of(&three.all[who].here.device);
                    let how = match (names.is_empty(), HARMS[how]) {
                        (true, _) => continue,
                        // Made from what is there, which another harm may have left past opening.
                        (_, Harm::OtherKey) => Harm::Foreign,
                        (_, how) => how,
                    };
                    let name = &names[file % names.len()];
                    if body(&three.fake, &format!("sealed/{name}")).is_empty() {
                        continue;
                    }
                    harmed(&three.fake, name, how);
                }
                Step::Short(fetches) => three.fake.truncate_next(fetches),
                Step::StartedOver(who) => {
                    let _ = std::fs::remove_dir_all(home_of(&three.setting, &three.all[who].here.device));
                }
            }
        }
        three.fake.truncate_next(0);
        three.settled();
        three.agree(&titles.iter().map(String::as_str).collect::<Vec<_>>());
    }
}
