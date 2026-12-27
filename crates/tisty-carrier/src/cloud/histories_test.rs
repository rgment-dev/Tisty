use super::*;
use crate::fakes::{Counting, Fake};
use tisty_core::seal::{Seal, line};

fn with_live(said: &[u8]) -> Fake {
    let (fake, dir) = (Fake::drive(), tempfile::tempdir().unwrap());
    let at = dir.path().join("live");
    std::fs::write(&at, said).unwrap();
    fake.put("store/dev_a/active.tisty", &at, crate::Expect::Any)
        .unwrap();
    fake
}

fn sealed_as(seg: u32) -> String {
    let key = tisty_core::signing::SigningKey::from_bytes(&[3; 32]);
    let seal = Seal {
        seg,
        at: 0,
        tip: [0; 32],
        n: 1,
        closed: false,
    };
    format!(
        "{{\"v\":20,\"op\":\"task.add\"}}\n{}",
        line(&key, "dev_a", &seal)
    )
}

fn seen(name: &str, bytes: u64) -> Seen {
    Seen {
        name: name.to_string(),
        bytes,
        hash: String::new(),
        revision: String::new(),
    }
}

fn of(device: &str, closed: &[u64], live: Option<u64>) -> Vec<Seen> {
    let closed = closed
        .iter()
        .enumerate()
        .map(|(at, bytes)| seen(&format!("store/{device}/{:06}.tisty", at + 1), *bytes));
    let live = live.map(|bytes| seen(&format!("store/{device}/active.tisty"), bytes));
    closed.chain(live).collect()
}

// The live segment behind says the number it has in a history whose closed ones are all there.
fn held(behind: &[Seen], kept: &[Seen]) -> bool {
    let closed = behind
        .iter()
        .filter(|one| matches!(segment_of(&one.name), Some((_, Some(_)))));
    let number = closed.count() as u32 + 1;
    held_from(behind, kept, &with_live(sealed_as(number).as_bytes()))
}

fn held_from(behind: &[Seen], kept: &[Seen], from: &Fake) -> bool {
    not_held(behind, kept, from).unwrap().is_empty()
}

#[test]
fn a_history_that_went_on_after_the_copy_holds_it() {
    let behind = of("dev_a", &[900], Some(40));

    assert!(held(&behind, &of("dev_a", &[900], Some(40))));
    assert!(held(&behind, &of("dev_a", &[900], Some(41))));
    assert!(!held(&behind, &of("dev_a", &[900], Some(39))));
    assert!(!held(&behind, &of("dev_a", &[900], None)));
}

#[test]
fn a_history_closed_once_or_more_since_the_copy_holds_it_however_short_its_live_segment() {
    let behind = of("dev_a", &[900], Some(40));

    assert!(held(&behind, &of("dev_a", &[900, 950], Some(3))));
    assert!(held(&behind, &of("dev_a", &[900, 950, 910, 920], Some(3))));
    assert!(held(&behind, &of("dev_a", &[900, 950], None)));
    assert!(held(
        &of("dev_a", &[], Some(40)),
        &of("dev_a", &[950], Some(3))
    ));
}

#[test]
fn a_segment_seen_both_closed_and_still_live_is_told_by_the_closed_one() {
    let behind = of("dev_a", &[900], Some(40));

    assert!(held(&behind, &of("dev_a", &[900, 950], Some(950))));
    assert!(!held(
        &of("dev_a", &[900], Some(960)),
        &of("dev_a", &[900, 950], Some(970))
    ));
}

#[test]
fn a_computer_that_wrote_late_behind_is_not_held() {
    let late = of("dev_a", &[900], Some(60));
    let late_and_closed = of("dev_a", &[900, 990], Some(5));

    assert!(!held(&late, &of("dev_a", &[900], Some(40))));
    assert!(!held(&late, &of("dev_a", &[900, 50], Some(70))));
    assert!(!held(&late_and_closed, &of("dev_a", &[900], Some(9_000))));
    assert!(!held(
        &late_and_closed,
        &of("dev_a", &[900, 950], Some(9_000))
    ));
}

#[test]
fn whatever_leaves_a_doubt_is_not_held() {
    let whole = of("dev_a", &[900, 950], Some(40));
    let gap: Vec<Seen> = whole.iter().skip(1).cloned().collect();
    let mut twice = whole.clone();
    twice.push(seen("store/dev_a/0000001.tisty", 900));
    let mut strange = whole.clone();
    strange.push(seen("store/dev_a/active (1).tisty", 40));

    for odd in [&twice, &strange] {
        assert!(!held(odd, &whole), "{odd:?}");
    }
    for odd in [&gap, &twice, &strange] {
        assert!(!held(&whole, odd), "{odd:?}");
    }
}

#[test]
fn a_computer_with_nothing_kept_is_the_only_one_named() {
    let mut behind = of("dev_a", &[], Some(40));
    behind.extend(of("dev_b", &[], Some(10)));
    behind.push(seen("docs/aaaaaaaa-0001.md", 7));

    let late = not_held(&behind, &of("dev_a", &[], Some(50)), &Fake::drive()).unwrap();

    assert_eq!(late.into_iter().collect::<Vec<_>>(), ["dev_b"]);
    assert!(held(&[], &of("dev_a", &[], Some(50))));
}

#[test]
fn a_live_segment_left_alone_answers_to_the_number_its_own_seal_says() {
    let alone = |live| of("dev_a", &[], Some(live));
    let kept = of("dev_a", &[900, 950], Some(40));
    let second = with_live(sealed_as(2).as_bytes());
    let third = with_live(sealed_as(3).as_bytes());

    assert!(held_from(&alone(930), &kept, &second));
    assert!(!held_from(&alone(960), &kept, &second));
    assert!(held_from(&alone(40), &kept, &third));
    assert!(
        !held_from(&alone(60), &kept, &third),
        "bigger than the live one, smaller than the first"
    );
}

#[test]
fn a_live_segment_left_alone_that_says_no_number_is_not_held() {
    let kept = of("dev_a", &[900], Some(40));
    let unsealed = with_live(b"{\"v\":20,\"op\":\"task.add\"}\n");

    assert!(!held_from(&of("dev_a", &[], Some(30)), &kept, &unsealed));
    assert!(!held_from(
        &of("dev_a", &[], Some(30)),
        &kept,
        &Fake::drive()
    ));
}

#[test]
fn a_number_that_cannot_be_read_now_stops_the_look_instead_of_guessing() {
    let from = with_live(sealed_as(1).as_bytes());
    from.fail_after(0, Hitch::Unreachable(None, "cut".into()));

    let looked = not_held(
        &of("dev_a", &[], Some(30)),
        &of("dev_a", &[900], Some(4)),
        &from,
    );

    assert!(matches!(looked, Err(Hitch::Unreachable(..))));
}

#[test]
fn a_closed_segment_already_gone_behind_is_no_doubt_and_the_live_one_still_says_its_number() {
    let kept = of("dev_a", &[900, 950], Some(40));
    let left = |missing: usize, live| {
        let mut left = of("dev_a", &[900, 950], Some(live));
        left.remove(missing);
        left
    };
    let third = with_live(sealed_as(3).as_bytes());

    for missing in [0, 1] {
        assert!(held_from(&left(missing, 40), &kept, &third));
        assert!(
            !held_from(&left(missing, 60), &kept, &third),
            "written late, though smaller than the closed one that went ({missing})"
        );
    }
    let changed = [seen("store/dev_a/000002.tisty", 951)];
    assert!(!held_from(&changed, &kept, &third));
    assert!(held_from(&left(0, 40)[..1], &kept, &Fake::drive()));
}
