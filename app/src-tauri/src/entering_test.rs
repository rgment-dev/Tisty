use super::*;
use crate::handed::tests::{
    Shut, Two, done_with_the_first, key, says, sealed_with, syncing_over_webdav,
    syncing_with_onedrive, turned_on, two,
};
use tisty_core::Op;

fn seed(n: u8) -> Seed {
    Seed::from_bytes(&[n; 32])
}

#[test]
fn the_phrase_of_this_cloud_keeps_its_key_and_signs_for_this_computer_without_keeping_the_seed() {
    let two = two();
    sealed_with(&two, &key(7));

    entered(&two.asker, &Knocking::default(), &two.asking, (&seed(7), 0)).unwrap();

    assert_eq!(held(&two.asker).config.key_handed, Some(two.cloud.clone()));
    assert_eq!(
        crate::handed::kept(&two.cloud)
            .unwrap()
            .map(|one| one.named_for(&two.cloud)),
        Some(key(7).named_for(&two.cloud))
    );
    assert!(crate::identity::seed_here(&two.asker).unwrap().is_none());
    let asker = held(&two.asker);
    let here = &asker.config.device_id;
    assert!(asker.state.persons.names(&seed(7).root().person(), here));
}

#[test]
fn a_phrase_that_does_not_open_this_cloud_keeps_nothing() {
    let two = two();
    sealed_with(&two, &key(7));

    let refused =
        entered(&two.asker, &Knocking::default(), &two.asking, (&seed(4), 0)).unwrap_err();

    assert_eq!(refused.code, "phraseNotThisCloud");
    assert_eq!(held(&two.asker).config.key_handed, None);
    assert!(crate::handed::kept(&two.cloud).unwrap().is_none());
}

#[test]
fn a_phrase_of_another_person_than_the_one_the_log_names_is_refused() {
    let two = two();
    sealed_with(&two, &key(7));
    crate::identity::begun(&mut held(&two.asker), &seed(3)).unwrap();

    let refused =
        entered(&two.asker, &Knocking::default(), &two.asking, (&seed(7), 0)).unwrap_err();

    assert_eq!(refused.code, "phraseOtherPerson");
}

#[test]
fn the_other_computers_heard_from_come_latest_first_and_never_this_one() {
    let two = two();
    let mut session = held(&two.asker);
    for (device, at) in [("dev_old", 100), ("dev_new", 900), ("dev_mute", 0)] {
        let device = tisty_core::DeviceId(device.into());
        session
            .commit(Op::DeviceJoin {
                d: device.clone(),
                k: Some(tisty_core::DeviceKind::Machine),
                p: None,
            })
            .unwrap();
        if at > 0 {
            std::sync::Arc::make_mut(&mut session.state)
                .heard
                .insert(device, at);
        }
    }

    let said: Vec<String> = heard(&session).into_iter().map(|one| one.name).collect();

    assert_eq!(
        said,
        vec![
            tisty_core::config::nicknamed("dev_new"),
            tisty_core::config::nicknamed("dev_old"),
        ]
    );
}

#[test]
fn opening_with_the_phrase_takes_this_computer_s_ask_away() {
    let two = two();
    sealed_with(&two, &key(7));
    let knocking = Knocking::default();
    crate::handed::ask_now(&two.asker, &mut knocking.asked.lock().unwrap(), &two.asking).unwrap();

    entered(&two.asker, &knocking, &two.asking, (&seed(7), 0)).unwrap();

    assert!(knocking.asked.lock().unwrap().is_none());
    assert!(
        tisty_carrier::knock::knocks(&*two.plain, &two.asking.home)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_phrase_refused_for_another_person_keeps_no_key() {
    let two = two();
    sealed_with(&two, &key(7));
    crate::identity::begun(&mut held(&two.asker), &seed(3)).unwrap();

    assert!(entered(&two.asker, &Knocking::default(), &two.asking, (&seed(7), 0)).is_err());

    assert!(crate::handed::kept(&two.cloud).unwrap().is_none());
    assert_eq!(held(&two.asker).config.key_handed, None);
}

fn refused_by(hitch: fn() -> tisty_carrier::Hitch) -> (Refusal, Two) {
    let mut two = two();
    syncing_with_onedrive(&two.asker);
    two.asking.plain = std::sync::Arc::new(Shut(hitch));
    let refused =
        entered(&two.asker, &Knocking::default(), &two.asking, (&seed(7), 0)).expect_err("shut");
    (refused, two)
}

#[test]
fn a_phrase_typed_with_the_access_lost_says_who_no_longer_lets_tisty_in_and_keeps_nothing() {
    let (refused, two) = refused_by(|| tisty_carrier::Hitch::Lost);

    assert_eq!(refused.code, "cloudLost");
    assert_eq!(refused.name.as_deref(), Some("OneDrive"));
    assert_eq!(held(&two.asker).config.key_handed, None);
    assert!(crate::handed::kept(&two.cloud).unwrap().is_none());
}

#[test]
fn a_phrase_typed_into_another_account_names_the_one_that_answered() {
    let (refused, _two) = refused_by(|| tisty_carrier::Hitch::Elsewhere {
        found: "marisol@example.com".into(),
    });

    assert_eq!(refused.code, "cloudElsewhere");
    assert_eq!(refused.name.as_deref(), Some("marisol@example.com"));
}

#[test]
fn a_phrase_typed_while_the_cloud_is_out_of_reach_is_still_one_to_try_later() {
    let (refused, _two) =
        refused_by(|| tisty_carrier::Hitch::Unreachable(None, "no answer".into()));

    assert_eq!(refused.code, "cloudNotNow");
}

#[test]
fn a_phrase_typed_into_a_cloud_gone_on_keeps_the_next_key_and_never_the_one_before() {
    let two = two();
    sealed_with(&two, &key(7));
    turned_on(&two, &CloudKey::of_turn(&seed(7), 1));

    let refused = entered(&two.asker, &Knocking::default(), &two.asking, (&seed(7), 0));
    assert!(refused.is_err());
    assert!(crate::handed::kept(&two.cloud).unwrap().is_none());

    entered(&two.asker, &Knocking::default(), &two.asking, (&seed(7), 1)).unwrap();

    assert_eq!(
        crate::handed::kept(&two.cloud)
            .unwrap()
            .map(|one| one.named_for(&two.cloud)),
        Some(CloudKey::of_turn(&seed(7), 1).named_for(&two.cloud))
    );
}

#[test]
fn a_phrase_typed_while_the_place_shows_a_key_the_log_left_behind_keeps_nothing() {
    let two = two();
    turned_on(&two, &CloudKey::of_turn(&seed(7), 1));
    held(&two.asker)
        .commit(Op::CloudSealed {
            s: two.cloud.clone(),
            k: Some(CloudKey::of_turn(&seed(7), 2).named_for(&two.cloud)),
        })
        .unwrap();

    let refused =
        entered(&two.asker, &Knocking::default(), &two.asking, (&seed(7), 1)).unwrap_err();

    assert_eq!(refused.code, "cloudNotNow");
    assert!(crate::handed::kept(&two.cloud).unwrap().is_none());
}

#[test]
fn a_phrase_is_tried_at_the_turn_the_place_is_on_and_not_the_one_last_heard() {
    let two = two();
    turned_on(&two, &CloudKey::of_turn(&seed(7), 1));

    assert_eq!(turn_there(&two.asking, 0).unwrap(), 1);
}

#[test]
fn a_place_brought_back_to_the_first_key_never_takes_a_machine_whose_log_names_the_next() {
    let two = two();
    syncing_over_webdav(&two.asker);
    let next = CloudKey::of_turn(&seed(7), 1);
    crate::handed::keep(&two.cloud, &next).unwrap();
    held(&two.asker)
        .commit(Op::CloudSealed {
            s: two.cloud.clone(),
            k: Some(next.named_for(&two.cloud)),
        })
        .unwrap();
    sealed_with(&two, &key(7));
    says(&two, &two.cloud);

    let turned = turn_there(&two.asking, 1).unwrap();
    let refused = entered(
        &two.asker,
        &Knocking::default(),
        &two.asking,
        (&seed(7), turned),
    )
    .unwrap_err();

    assert_eq!(turned, 0, "the place shows the key from before");
    assert_eq!(refused.code, "cloudNotNow");
    let kept = crate::handed::kept(&two.cloud).unwrap().unwrap();
    assert_eq!(kept.turned(), 1);
    let session = held(&two.asker);
    let logged = session.state.sealed.get(&two.cloud);
    assert_eq!(logged, Some(&next.named_for(&two.cloud)));
}

fn typed(two: &Two, heard: u32) -> Answer<()> {
    let turned = turn_there(&two.asking, heard)?;
    entered(
        &two.asker,
        &Knocking::default(),
        &two.asking,
        (&seed(7), turned),
    )
}

#[test]
fn a_phrase_opens_a_cloud_whose_word_is_missing_at_the_turn_its_marks_tell() {
    let first = two();
    sealed_with(&first, &key(7));
    let next = two();
    sealed_with(&next, &CloudKey::of_turn(&seed(7), 1));
    done_with_the_first(&next);

    typed(&first, 0).unwrap();
    typed(&next, 0).unwrap();

    let turned = |two: &Two| crate::handed::kept(&two.cloud).unwrap().unwrap().turned();
    assert_eq!((turned(&first), turned(&next)), (0, 1));
}

#[test]
fn a_mark_no_word_nor_mark_before_it_leads_to_keeps_nothing() {
    let two = two();
    sealed_with(&two, &CloudKey::of_turn(&seed(7), 1));

    let refused = typed(&two, 0).unwrap_err();

    assert_eq!(refused.code, "phraseNotThisCloud");
    assert!(crate::handed::kept(&two.cloud).unwrap().is_none());
}

#[test]
fn a_machine_that_heard_of_the_next_key_never_keeps_the_first_while_the_word_is_missing() {
    let two = two();
    sealed_with(&two, &key(7));

    let refused = typed(&two, 1).unwrap_err();

    assert_eq!(refused.code, "cloudNotNow");
    assert!(crate::handed::kept(&two.cloud).unwrap().is_none());
}
