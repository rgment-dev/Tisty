use super::*;

const NEWEST: u64 = if NEXT { 1 } else { 0 };

#[test]
fn every_minor_of_a_served_major_up_to_the_newest_is_served() {
    assert_eq!(served("1.0.0"), Ok(Version::new(1, 0, 0)));
    assert_eq!(newest(), Version::new(1, NEWEST, 0));
}

#[test]
fn every_minor_served_says_the_first_tisty_that_has_it() {
    let each = SERVED
        .iter()
        .flat_map(|&(major, newest)| (0..=newest).map(move |minor| (major, minor)));
    let told: Vec<_> = SINCE.iter().map(|(minor, _)| *minor).collect();
    assert_eq!(told, each.collect::<Vec<_>>());
    assert!(SINCE.is_sorted_by(|(_, one), (_, next)| one <= next));
}

#[test]
fn a_patch_above_zero_is_served() {
    assert_eq!(served("1.0.7"), Ok(Version::new(1, 0, 7)));
}

#[test]
fn a_major_tisty_no_longer_serves_is_refused() {
    assert_eq!(
        serves(&Version::new(1, 9, 0), &[(2, 0)]),
        Err(Refusal::ApiMajor(Version::new(1, 9, 0)))
    );
    assert_eq!(
        served("0.9.0"),
        Err(Refusal::ApiMajor(Version::new(0, 9, 0)))
    );
}

#[test]
fn a_major_newer_than_tisty_knows_is_ahead() {
    assert_eq!(
        served("2.0.0"),
        Err(Refusal::ApiAhead(Version::new(2, 0, 0)))
    );
}

#[test]
fn a_minor_newer_than_tisty_knows_is_ahead() {
    assert_eq!(
        served(&format!("1.{}.0", NEWEST + 1)),
        Err(Refusal::ApiAhead(Version::new(1, NEWEST + 1, 0)))
    );
}

#[test]
fn the_minor_still_being_built_is_served_only_behind_its_flag() {
    let asked = served("1.1.0");
    match NEXT {
        true => assert_eq!(asked, Ok(Version::new(1, 1, 0))),
        false => assert_eq!(asked, Err(Refusal::ApiAhead(Version::new(1, 1, 0)))),
    }
}

#[test]
fn anything_but_a_plain_semver_is_unreadable() {
    for said in ["1.0", "^1.0", "1.0.0-beta", "1.0.0+x", "", "one"] {
        assert_eq!(
            served(said),
            Err(Refusal::ApiUnreadable(said.to_owned())),
            "{said}"
        );
    }
}
