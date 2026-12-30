use serde_json::json;

use super::*;

#[test]
fn what_comes_whole_is_read_with_the_mark_some_programs_put_first() {
    assert_eq!(fields(b"{\"stop\":true}"), Some(json!({ "stop": true })));
    assert_eq!(
        fields("\u{feff}{\"stop\":true}\r\n".as_bytes()),
        Some(json!({ "stop": true }))
    );
    for nothing in ["", " \r\n", "\u{feff}", "\u{feff}\n"] {
        assert_eq!(fields(nothing.as_bytes()), Some(Value::Null), "{nothing:?}");
    }
}

#[test]
fn a_text_cut_in_the_middle_of_a_letter_loses_only_that_letter() {
    let reads = |said: &str| fields(said.as_bytes()).unwrap()["a"].clone();
    assert_eq!(reads(r#"{"a":"x \ud83d"}"#), "x \u{fffd}");
    assert_eq!(reads(r#"{"a":"\ude00 x"}"#), "\u{fffd} x");
    assert_eq!(reads(r#"{"a":"\ud83d\n\ud83d\ude00"}"#), "\u{fffd}\n😀");
    assert_eq!(reads(r#"{"a":"\\ud83d \ud83d"}"#), "\\ud83d \u{fffd}");
    assert_eq!(reads(r#"{"b":"\ud83d","a":true}"#), true);
}

#[test]
fn what_stops_halfway_or_is_no_json_is_not_read() {
    for said in [
        "{\"stop\":tr",
        "{\"stop\":\"\\ud83",
        "{\"a\":\"\\",
        "stop",
        "\u{feff}{",
    ] {
        assert_eq!(fields(said.as_bytes()), None, "{said}");
    }
}
