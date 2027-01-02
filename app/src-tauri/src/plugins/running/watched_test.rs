use serde_json::{Value, json};

use super::*;
use crate::plugins::kept::watches::testing::holding;

#[test]
fn what_a_type_of_document_lets_out_reaches_every_plugin_that_watches() {
    let was = State::default();
    let mut now = State::default();
    assert!(!events::types_judged((&was, &now)));
    let kind = "recipe".to_owned();
    now.policies.kinds.insert(kind, Default::default());
    assert!(events::types_judged((&was, &now)));
}

#[test]
fn what_a_plugin_keeps_on_every_computer_moves_for_it_alone_wherever_it_was_written() {
    use tisty_core::event::{DeviceId, Event, Op, OwnKept};
    let record = holding(&[]);
    let kept = |was: &State, whose, drawer: &str, value| {
        let d = OwnKept {
            whose,
            drawer: drawer.to_owned(),
            of: None,
            key: "zoom".to_owned(),
            value,
        };
        let from = DeviceId("another_one".to_owned());
        let mut now = was.clone();
        now.apply(&Event::new(from, jiff::Timestamp::now(), Op::OwnKept { d }));
        now
    };
    let before = State::default();
    assert!(!kept_moved((&before, &before), &record));
    let after = kept(&before, whose(&record), OWN, Some(json!(1)));
    assert!(kept_moved((&before, &after), &record));
    let changed = kept(&after, whose(&record), OWN, Some(json!(2)));
    assert!(kept_moved((&after, &changed), &record));
    let gone = kept(&changed, whose(&record), OWN, None);
    assert!(kept_moved((&changed, &gone), &record));

    let mut other = whose(&record);
    other.plugin = "another".to_owned();
    for (theirs, drawer) in [(other, OWN), (whose(&record), "tisty")] {
        let now = kept(&after, theirs, drawer, Some(json!(1)));
        assert_ne!(now.plugin_data, after.plugin_data);
        assert!(!kept_moved((&after, &now), &record), "{drawer}");
    }
}

#[test]
fn what_no_event_says_wakes_only_what_is_made_with_it() {
    let drawn = |day, diagrams: Option<&str>, languages: Value| {
        Some(Around {
            day: jiff::civil::date(2026, 12, day),
            sync: None,
            diagrams: diagrams.map(str::to_owned),
            drawers: serde_json::from_value(json!({ "languages": languages })).unwrap(),
        })
    };
    let around = |day, diagrams| drawn(day, diagrams, json!({}));
    let mut seen = Surroundings::default();
    assert!(seen.moved(None).is_empty());
    assert_eq!(seen.moved(around(1, None)), [TASKS, DOCS, SYNC]);
    assert!(seen.moved(around(1, None)).is_empty());
    assert_eq!(seen.moved(around(1, Some("diagrams"))), [DOCS]);
    assert_eq!(seen.moved(around(2, Some("diagrams"))), [TASKS, DOCS]);
    let tables = || drawn(2, Some("diagrams"), json!({ "csv": "tables" }));
    assert_eq!(seen.moved(tables()), [DOCS]);
    assert!(seen.moved(tables()).is_empty());
    assert_eq!(seen.moved(around(2, Some("diagrams"))), [DOCS]);
}
