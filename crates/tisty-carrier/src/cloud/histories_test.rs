use super::*;
use crate::fakes::{Counting, Fake};
use tisty_core::seal::{Seal, line};

// Every size here is this much more, so a live segment has room for the seal that names it.
const ROOM: u64 = 1000;

struct Place {
    listed: Vec<Seen>,
    remote: Fake,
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
    line(&key, "dev_a", &seal)
}

fn seen(name: &str, bytes: u64) -> Seen {
    Seen {
        name: name.to_string(),
        bytes: ROOM + bytes,
        hash: String::new(),
        revision: String::new(),
    }
}

/// A place with these closed segments and a live one, whose seal says the number given or none.
fn place(closed: &[u64], live: Option<(Option<u32>, u64)>) -> Place {
    let remote = Fake::drive();
    let mut listed: Vec<Seen> = closed
        .iter()
        .enumerate()
        .map(|(at, bytes)| seen(&format!("store/dev_a/{:06}.tisty", at + 1), *bytes))
        .collect();
    if let Some((number, bytes)) = live {
        let sealed = number.map(sealed_as).unwrap_or_default();
        let padding = usize::try_from(ROOM + bytes).unwrap() - sealed.len() - 1;
        let said = format!("{}\n{sealed}", "x".repeat(padding));
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join("live");
        std::fs::write(&at, said).unwrap();
        let named = "store/dev_a/active.tisty";
        remote.put(named, &at, crate::Expect::Any).unwrap();
        listed.push(seen(named, bytes));
    }
    Place { listed, remote }
}

/// One where all went up: the live segment is the one after the closed.
fn of(closed: &[u64], live: Option<u64>) -> Place {
    let next = u32::try_from(closed.len()).unwrap() + 1;
    place(closed, live.map(|bytes| (Some(next), bytes)))
}

fn looked(behind: &Place, kept: &Place) -> Result<BTreeSet<String>, Hitch> {
    fn side(of: &Place) -> Side<'_> {
        Side {
            listed: &of.listed,
            from: From::Cloud(&of.remote),
        }
    }
    not_held(&side(behind), &side(kept))
}

fn held(behind: &Place, kept: &Place) -> bool {
    looked(behind, kept).unwrap().is_empty()
}

#[test]
fn a_history_that_went_on_after_the_copy_holds_it() {
    let behind = of(&[900], Some(40));

    assert!(held(&behind, &of(&[900], Some(40))));
    assert!(held(&behind, &of(&[900], Some(41))));
    assert!(!held(&behind, &of(&[900], Some(39))));
    assert!(!held(&behind, &of(&[900], None)));
}

#[test]
fn a_history_closed_once_or_more_since_the_copy_holds_it_however_short_its_live_segment() {
    let behind = of(&[900], Some(40));

    assert!(held(&behind, &of(&[900, 950], Some(3))));
    assert!(held(&behind, &of(&[900, 950, 910, 920], Some(3))));
    assert!(held(&behind, &of(&[900, 950], None)));
    assert!(held(&of(&[], Some(40)), &of(&[950], Some(3))));
}

#[test]
fn a_segment_seen_both_closed_and_still_live_is_told_by_the_closed_one() {
    let kept = place(&[900, 950], Some((Some(2), 950)));

    assert!(held(&of(&[900], Some(40)), &kept));
    assert!(!held(&of(&[900], Some(960)), &kept));
}

#[test]
fn what_was_written_late_is_not_held_by_the_live_segment_before_it_however_big() {
    let late = of(&[900, 950], Some(5));
    let stale = |bytes| place(&[900, 950], Some((Some(2), bytes)));

    assert!(!held(&late, &stale(940)));
    assert!(!held(&late, &stale(9_000)));
    assert!(held(&late, &of(&[900, 950], Some(5))));
}

#[test]
fn a_live_segment_behind_older_than_the_closed_ones_beside_it_is_held_by_its_closed_twin() {
    let stale = place(&[900, 950], Some((Some(2), 940)));

    assert!(held(&stale, &of(&[900, 950], Some(5))));
    assert!(held(&stale, &of(&[900, 950], None)));
    assert!(held(&stale, &of(&[900, 950, 920], Some(5))));
}

#[test]
fn a_computer_that_wrote_late_behind_is_not_held() {
    let late = of(&[900], Some(60));
    let late_and_closed = of(&[900, 990], Some(5));

    assert!(!held(&late, &of(&[900], Some(40))));
    assert!(!held(&late, &of(&[900, 50], Some(70))));
    assert!(!held(&late_and_closed, &of(&[900], Some(9_000))));
    assert!(!held(&late_and_closed, &of(&[900, 950], Some(9_000))));
}

#[test]
fn whatever_leaves_a_doubt_is_not_held() {
    let whole = || of(&[900, 950], Some(40));
    let mut gap = whole();
    gap.listed.remove(0);
    let mut twice = whole();
    twice.listed.push(seen("store/dev_a/0000001.tisty", 900));

    assert!(!held(&twice, &whole()));
    for odd in [&gap, &twice] {
        assert!(!held(&whole(), odd), "{:?}", odd.listed);
    }
}

#[test]
fn a_copy_of_a_segment_under_another_name_tells_nothing_of_a_history() {
    let name = "store/dev_a/active (1).tisty";
    let mut copied = of(&[900], Some(40));
    copied.listed.push(seen(name, 9_000));

    assert!(held(&copied, &of(&[900], Some(40))));
    assert!(!held(&copied, &of(&[900], Some(39))));
    assert!(stray_copy(name));
    for ours in [
        "store/dev_a/active.tisty",
        "store/dev_a/000001.sig",
        "docs/dev_a-0001.md",
    ] {
        assert!(!stray_copy(ours), "{ours}");
    }
}

#[test]
fn a_computer_with_nothing_kept_is_the_only_one_named() {
    let mut behind = of(&[], Some(40));
    behind.listed.push(seen("store/dev_b/active.tisty", 10));
    behind.listed.push(seen("docs/aaaaaaaa-0001.md", 7));
    let kept = of(&[], Some(50));

    let late = looked(&behind, &kept).unwrap();

    assert_eq!(late.into_iter().collect::<Vec<_>>(), ["dev_b"]);
    assert!(held(&place(&[], None), &kept));
}

#[test]
fn a_live_segment_left_alone_answers_to_the_number_its_own_seal_says() {
    let alone = |number, live| place(&[], Some((Some(number), live)));
    let kept = of(&[900, 950], Some(40));

    assert!(held(&alone(2, 930), &kept));
    assert!(!held(&alone(2, 960), &kept));
    assert!(held(&alone(3, 40), &kept));
    assert!(
        !held(&alone(3, 60), &kept),
        "bigger than the live one, smaller than the first"
    );
}

#[test]
fn a_live_segment_that_says_no_number_is_held_only_where_none_ever_closed() {
    let unsealed = |closed: &[u64], bytes| place(closed, Some((None, bytes)));

    assert!(held(&unsealed(&[], 30), &unsealed(&[], 40)));
    assert!(held(&unsealed(&[], 30), &of(&[], Some(40))));
    assert!(!held(&unsealed(&[], 50), &of(&[], Some(40))));
    assert!(!held(&unsealed(&[], 30), &of(&[900], Some(40))));
    assert!(!held(&unsealed(&[900], 30), &of(&[900], Some(40))));
    assert!(!held(&of(&[900], Some(30)), &unsealed(&[900], 40)));
}

#[test]
fn a_number_that_cannot_be_read_now_stops_the_look_instead_of_guessing() {
    let cut = || Hitch::Unreachable(None, "cut".into());
    let (behind, kept) = (of(&[900], Some(30)), of(&[900], Some(40)));
    behind.remote.fail_after(0, cut());
    assert!(matches!(
        looked(&behind, &kept),
        Err(Hitch::Unreachable(..))
    ));

    let (behind, kept) = (of(&[900], Some(30)), of(&[900], Some(40)));
    kept.remote.fail_after(0, cut());
    assert!(matches!(
        looked(&behind, &kept),
        Err(Hitch::Unreachable(..))
    ));
}

#[test]
fn a_closed_segment_already_gone_behind_is_no_doubt_and_the_live_one_still_says_its_number() {
    let kept = of(&[900, 950], Some(40));
    let left = |missing: usize, live| {
        let mut left = of(&[900, 950], Some(live));
        left.listed.remove(missing);
        left
    };

    for missing in [0, 1] {
        assert!(held(&left(missing, 40), &kept));
        assert!(
            !held(&left(missing, 60), &kept),
            "written late, though smaller than the closed one that went ({missing})"
        );
    }
    let mut changed = place(&[], None);
    changed.listed.push(seen("store/dev_a/000002.tisty", 951));
    assert!(!held(&changed, &kept));
    let mut closed_alone = place(&[], None);
    closed_alone
        .listed
        .push(seen("store/dev_a/000002.tisty", 950));
    assert!(held(&closed_alone, &kept));
}
