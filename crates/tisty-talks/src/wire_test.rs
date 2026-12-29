use std::io::{BufReader, Cursor, repeat};

use super::*;

fn read(line: &[u8]) -> Option<Heard> {
    let line = String::from_utf8(line.to_vec()).unwrap();
    let signed = line
        .replacen('{', r#"{"jsonrpc":"2.0","#, 1)
        .replace(",}", "}");
    super::read(signed.as_bytes()).unwrap()
}

#[test]
fn a_line_with_no_end_within_the_limit_is_an_error_and_not_a_message() {
    let mut endless = BufReader::new(repeat(b'a'));
    let mut into = Vec::with_capacity(LONGEST_LINE as usize + 1);
    let failed = next_line(&mut endless, &mut into).unwrap_err();
    assert_eq!(failed.kind(), ErrorKind::InvalidData);
    assert_eq!(into.len() as u64, LONGEST_LINE + 1);
}

#[test]
fn a_last_line_with_no_newline_is_still_read() {
    let mut from = Cursor::new(b"first\nlast".to_vec());
    let mut into = Vec::new();
    assert!(next_line(&mut from, &mut into).unwrap());
    assert_eq!(into, b"first\n");
    assert!(next_line(&mut from, &mut into).unwrap());
    assert_eq!(into, b"last");
    assert!(!next_line(&mut from, &mut into).unwrap());
}

#[test]
fn half_a_character_is_read_as_one_not_known() {
    let title = |line: &[u8]| match read(line) {
        Some(Heard::Told { params, .. }) => params.as_str().map(str::to_owned),
        _ => None,
    };
    for (written, meant) in [
        (r"Fix \ud83d", "Fix \u{fffd}"),
        (r"\ud83d\ude00", "\u{1f600}"),
        (r"\ud83d\ud83d\ude00", "\u{fffd}\u{1f600}"),
        (r"\ude00 \\ud83d", "\u{fffd} \\ud83d"),
        (r"\u00e9", "é"),
    ] {
        let line = format!(r#"{{"method":"m","params":"{written}"}}"#);
        assert_eq!(title(line.as_bytes()).as_deref(), Some(meant), "{written}");
    }
}

#[test]
fn a_signed_line_is_read_whole_or_ends_it_and_one_unsigned_never_counts() {
    let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
    let many = format!("[{}0]", "{\"\":0},".repeat(300_000));
    let whole = r#"{"command":"ls"}"#;
    let twice = r#"{"command":"ls","command":"rm"}"#;
    for (params, reads) in [
        (&*deep, false),
        (&*many, false),
        ("NaN", false),
        ("1e999", false),
        (twice, false),
        (whole, true),
    ] {
        let signed = format!(r#"{{"jsonrpc":"2.0","method":"m","params":{params}}}"#);
        let read = super::read(format!("{signed}\n").as_bytes());
        assert_eq!(
            read.is_ok_and(|one| one.is_some()),
            reads,
            "{}",
            &params[..5]
        );
        assert_eq!(
            super::read(format!("[{signed}]\n").as_bytes()),
            Err(Unreadable)
        );
        assert_eq!(
            super::read(format!("[debug] -> {signed}\n").as_bytes()),
            Ok(None)
        );
        for sign in ["", r#""\u006asonrpc":"2.0","#] {
            let unsigned = format!("{{{sign}\"method\":\"m\",\"params\":{params}}}\n");
            assert_eq!(super::read(unsigned.as_bytes()), Ok(None));
        }
    }
    let cut = br#"{"jsonrpc":"2.0","method":"m","par"#;
    assert_eq!(super::read(cut), Ok(None), "cut short with the agent");
    let other = b"{\"jsonrpc\":\"1.0\",\"method\":\"m\"}\n";
    assert_eq!(super::read(other), Err(Unreadable));
}

#[test]
fn a_line_says_what_it_says_whatever_others_turn_on() {
    let params = r#"{"$serde_json::private::RawValue":"{\"command\":\"ls\"}"}"#;
    let line = format!(r#"{{"method":"m","params":{params}}}"#);
    let Some(Heard::Told { params, .. }) = read(line.as_bytes()) else {
        panic!("it was not read");
    };
    assert_eq!(
        params["$serde_json::private::RawValue"],
        r#"{"command":"ls"}"#
    );
}

#[test]
fn a_long_table_an_honest_tool_brings_is_read() {
    let rows = vec![r#"{"id":1,"name":"a","at":2}"#; 70_000].join(",");
    let line = format!(r#"{{"method":"m","params":[{rows}]}}"#);
    assert!(read(line.as_bytes()).is_some());
}

#[test]
fn a_null_id_is_no_id_at_all() {
    let told = read(br#"{"id":null,"method":"session/update"}"#);
    assert!(matches!(told, Some(Heard::Told { .. })));
    assert_eq!(read(br#"{"id":null,"result":{}}"#), None);
}

#[test]
fn an_error_is_an_error_even_with_no_code() {
    let heard = read(br#"{"id":1,"error":{"message":"no"}}"#);
    assert_eq!(
        heard,
        Some(Heard::Answered {
            id: 1,
            answer: Err(0)
        })
    );
}

#[test]
fn a_word_that_is_no_message_is_passed_over() {
    for line in [&b"starting up"[..], b"[1]", b"{}"] {
        assert_eq!(read(line), None);
    }
    let nameless = br#"{"jsonrpc":"2.0","method":7,"id":1}"#;
    assert_eq!(super::read(nameless), Err(Unreadable));
}

#[test]
fn an_answer_is_known_however_its_number_is_said_back() {
    for id in ["3", "3.0", r#""3""#] {
        let line = format!(r#"{{"id":{id},"result":{{}}}}"#);
        assert!(
            matches!(read(line.as_bytes()), Some(Heard::Answered { id: 3, .. })),
            "{id}"
        );
    }
    for id in ["3.5", "-3", r#""x""#, "[3]"] {
        assert_eq!(
            read(format!(r#"{{"id":{id},"result":{{}}}}"#).as_bytes()),
            None,
            "{id}"
        );
    }
}
