use serde_json::json;

use super::*;

fn asked(one: serde_json::Value) -> Result<MirrorAsked, serde_json::Error> {
    serde_json::from_value(one)
}

#[test]
fn the_words_that_open_a_file_are_taken_as_they_are_sent() {
    let head = "---\nkind: x\n---\n";
    let one = asked(json!({
        "from": { "things": [{ "own": "k" }] },
        "to": [{ "place": "inbox", "head": head }],
        "way": "out",
    }));
    let to = one.unwrap().to.0.unwrap().into_iter().next().unwrap();
    assert_eq!(to.head.0.unwrap().into_string(), head);
}

#[test]
fn a_mirror_with_nowhere_to_go_comes_to_tisty_and_each_way_is_said_in_full() {
    let from = json!({ "things": [{ "place": "inbox", "file": "log.md" }] });
    let one = asked(json!({ "from": from, "way": "in" })).unwrap();
    assert!(one.to.0.is_none() && one.asks.0.is_none());
    let half = json!({ "from": from, "way": "in", "asks": { "in": true } });
    assert!(asked(half).is_err(), "each way is said, so none is guessed");
    let null = json!({ "from": from, "way": "in", "to": null });
    assert!(asked(null).is_err());
}
