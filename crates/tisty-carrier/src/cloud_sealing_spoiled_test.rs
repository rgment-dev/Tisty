use super::*;

#[test]
fn a_change_of_key_goes_past_what_does_not_open_and_both_come_back() {
    let world = told(&[
        ON,
        Step::Round(1),
        Step::Damaged(true),
        Step::Damaged(false),
        Step::Rekeyed(0, Until::Switched),
        Step::Finished(1, true),
        Step::Rekeyed(0, Until::Done),
        Step::Rekeyed(1, Until::Done),
    ]);
    let there = held_by(&world.fake, Some(2), &Damaged::new());
    assert_eq!(
        there.get(&doc_name()).map(Vec::as_slice),
        Some(BODY.as_bytes())
    );
    assert!(there.values().any(|body| body == PICTURE));
    assert_eq!(world.watch().damaged.len(), 2);
}

#[test]
fn a_cloud_taken_to_the_clear_goes_past_what_does_not_open_and_both_come_back() {
    let world = told(&[
        ON,
        Step::Round(1),
        Step::WipedBehind(0),
        Step::Damaged(true),
        Step::Damaged(false),
        Step::Turned(0, Until::Done),
        Step::Round(1),
        Step::WipedBehind(0),
    ]);
    let there = held_by(&world.fake, None, &Damaged::new());
    assert_eq!(
        there.get(&doc_name()).map(Vec::as_slice),
        Some(BODY.as_bytes())
    );
    assert!(there.values().any(|body| body == PICTURE));
    assert_eq!(world.watch().damaged.len(), 2);
}

#[test]
fn a_picture_spoiled_once_the_next_copy_has_it_whole_goes_with_the_copy_before() {
    let world = told(&[
        ON,
        Step::Round(1),
        Step::Round(1),
        Step::Rekeyed(0, Until::Switched),
        Step::Stale(0, 1, 0),
        Step::Rekeyed(0, Until::Done),
        Step::Wrote(0),
        Step::Rekeyed(1, Until::Closed),
        Step::Turned(1, Until::OneStep),
        Step::Damaged(false),
    ]);
    let there = held_by(&world.fake, Some(2), &Damaged::new());
    assert!(there.values().any(|body| body == PICTURE));
    assert_eq!(world.watch().damaged.len(), 1);
}

#[test]
fn a_spoiled_picture_with_no_whole_one_in_force_is_still_owed() {
    let world = told_of(&[ON, Step::Round(1), Step::Damaged(false)]);
    let (name, body) = world.watch().owed.first().cloned().unwrap();
    let place = placed(in_force(&world.said()), &name);
    world.fake.delete(&place, None).unwrap();
    assert!(world.looked_at("taken away").is_err());

    let mut other = body;
    other[0] ^= 1;
    world.planted(&place, &other);
    assert!(world.looked_at("spoiled in another way").is_err());
}
