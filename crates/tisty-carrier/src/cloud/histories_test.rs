use super::*;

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

fn held(behind: &[Seen], kept: &[Seen]) -> bool {
    not_held(behind, kept).is_empty()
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

    for odd in [&gap, &twice, &strange] {
        assert!(!held(odd, &whole), "{odd:?}");
        assert!(!held(&whole, odd), "{odd:?}");
    }
}

#[test]
fn a_computer_with_nothing_kept_is_the_only_one_named() {
    let mut behind = of("dev_a", &[], Some(40));
    behind.extend(of("dev_b", &[], Some(10)));
    behind.push(seen("docs/aaaaaaaa-0001.md", 7));

    let late = not_held(&behind, &of("dev_a", &[], Some(50)));

    assert_eq!(late.into_iter().collect::<Vec<_>>(), ["dev_b"]);
    assert!(held(&[], &of("dev_a", &[], Some(50))));
}
