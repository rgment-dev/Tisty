use tisty_share_proto::seed::Seed;

use super::*;

const CLOUD: &str = "store_one";

fn key(turned: u32) -> CloudKey {
    CloudKey::of_turn(&Seed::from_bytes(&[7; 32]), turned)
}

fn named(turned: u32) -> String {
    key(turned).named_for(CLOUD)
}

#[test]
fn the_key_the_log_names_is_past_only_once_this_machine_left_it_for_a_later_one() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    assert!(!is_past(home, &named(0)));

    went_on(home, CLOUD, Some(&named(0)), (&key(0), &key(1))).unwrap();

    assert!(is_past(home, &named(0)));
    assert!(!is_past(home, &named(1)));
    assert!(!is_past(home, &named(2)));
}

#[test]
fn a_machine_that_leaves_two_keys_before_it_reads_the_log_again_still_knows_the_first_is_past() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    went_on(home, CLOUD, Some(&named(0)), (&key(0), &key(1))).unwrap();

    went_on(home, CLOUD, Some(&named(0)), (&key(1), &key(2))).unwrap();

    assert!(is_past(home, &named(0)));
}

#[test]
fn an_older_key_or_one_the_log_does_not_name_is_never_taken_for_past() {
    for (logged, keys) in [
        (Some(named(1)), (key(1), key(0))),
        (Some(named(2)), (key(0), key(1))),
        (Some(named(0)), (key(0), key(0))),
        (None, (key(0), key(1))),
    ] {
        let home = tempfile::tempdir().unwrap();

        went_on(home.path(), CLOUD, logged.as_deref(), (&keys.0, &keys.1)).unwrap();

        assert!((0..3).all(|turned| !is_past(home.path(), &named(turned))));
    }
}
