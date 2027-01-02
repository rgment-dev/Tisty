use super::*;

fn after(now: Instant, millis: u64) -> Instant {
    now + Duration::from_millis(millis)
}

#[test]
fn who_waits_for_a_round_stops_when_it_is_given_up_or_takes_too_long() {
    let (tells, told) = mpsc::channel();
    let later = Instant::now() + Duration::from_secs(60);
    assert_eq!(waited(&told, later, &|| true), Err(Refused::Cancelled));
    assert_eq!(waited(&told, Instant::now(), &|| false), Err(Refused::Busy));
    drop(tells);
    assert_eq!(waited(&told, later, &|| true), Err(Refused::Busy));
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
}
