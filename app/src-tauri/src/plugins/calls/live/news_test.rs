use serde_json::json;

use super::*;
use crate::plugins::kept::watches::testing::watch;

#[test]
fn what_was_already_heard_is_not_told_again() {
    let kept = watch(false);
    let said = json!({ "items": [1, 2], "next": null });
    let first = kept.news(said.clone(), false).unwrap();
    assert_eq!((first.kind, &first.value), (LiveKind::Whole, &said));
    assert_eq!(kept.news(said.clone(), false), None);
    assert!(kept.news(said, true).is_some());
    let other = kept
        .news(json!({ "items": [1], "next": null }), false)
        .unwrap();
    assert_eq!(other.value["items"], json!([1]));
}

#[test]
fn of_what_only_grows_comes_what_is_new_or_was_said_anew() {
    let kept = watch(true);
    kept.news(json!({ "state": "working", "items": ["a", "b"] }), false);
    let more = kept
        .news(json!({ "state": "idle", "items": ["a", "B", "c"] }), false)
        .unwrap();
    assert_eq!(more.kind, LiveKind::More);
    assert_eq!(more.value, json!({ "state": "idle", "items": ["B", "c"] }));
    let shorter = kept.news(json!({ "state": "idle", "items": ["a"] }), false);
    assert_eq!(shorter.unwrap().kind, LiveKind::Whole);
    let afresh = kept.news(json!({ "state": "idle", "items": ["a", "b"] }), true);
    assert_eq!(afresh.unwrap().kind, LiveKind::Whole);
}
