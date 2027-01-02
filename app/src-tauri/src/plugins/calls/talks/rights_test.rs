use tisty_plugin::bridge::Method;
use tisty_plugin::family::door;
use tisty_plugin::family::testing::early;
use tisty_plugin::record::Installed;

use super::*;
use crate::plugins::door::pass::{let_in, testing::stands_without};
use held::OPEN;

const DOCS: &str = "docs.read";

fn holding(granted: &[&str]) -> Installed {
    let granted = granted
        .iter()
        .map(|id| json!({ "id": id, "required": false, "reach": "everything" }));
    let granted: Vec<_> = granted.collect();
    let record = json!({
        "id": "talks-rights", "name": "Rights", "version": "1.0.0", "api": "1.1.0", "print": "abc",
        "provenance": "reviewed", "declared": granted, "granted": granted,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

// None of them is let in yet, so the door that opens them is named here.
fn calling(record: Installed, call: &str) -> Pass {
    let_in(record, Method::Next(door(call).unwrap())).unwrap()
}

#[test]
fn a_call_ends_with_the_leave_to_open_and_only_a_message_with_the_one_to_send() {
    let _early = early();
    let record = holding(&[OPEN, SEND, PASS, DOCS]);
    for call in [
        "talks.check",
        "talks.list",
        "talks.get",
        "talks.fill",
        "talks.send",
        "talks.stop",
        "talks.close",
    ] {
        let pass = calling(record.clone(), call);

        assert!(rights(&pass, call).is_ok(), "{call}");

        assert!(!stands_without(&pass, OPEN), "{call}");
        assert_eq!(stands_without(&pass, SEND), call != SEND, "{call}");
        assert!(stands_without(&pass, PASS), "{call}");
        assert!(stands_without(&pass, DOCS), "{call}");
    }
}

#[test]
fn a_message_without_the_leave_to_open_is_refused() {
    let _early = early();
    let pass = calling(holding(&[SEND]), SEND);
    assert_eq!(rights(&pass, SEND), Err(Refused::Off));
}

#[test]
fn a_conversation_is_looked_for_only_by_one_that_is_open_and_may_open_it() {
    let _early = early();
    let approved = Approved::default();
    let asked = || opening::allowed(&approved, "talks-rights");
    assert_eq!(asked(), Err(Refused::Stopped));
    approved.open(holding(&[DOCS]));
    assert_eq!(asked(), Err(Refused::Off));
    approved.open(holding(&[OPEN]));
    assert_eq!(asked(), Ok(()));
}
