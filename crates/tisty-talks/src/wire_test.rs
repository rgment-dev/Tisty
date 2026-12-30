use std::io::{BufReader, Cursor, repeat};

use super::*;

fn read(line: &[u8]) -> Option<Heard> {
    super::read(line).unwrap()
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
fn a_message_there_is_no_reading_whole_is_told_from_a_word_that_is_none() {
    let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
    let many = format!("[{}0]", "{\"\":0},".repeat(PARTS_AT_MOST));
    for params in [&deep, &many] {
        let line = format!(r#"{{"jsonrpc":"2.0","method":"session/update","params":{params}}}"#);
        assert_eq!(
            super::read(line.as_bytes()),
            Ok(None),
            "cut short with the agent"
        );
        let line = format!("{line}\n");
        assert_eq!(super::read(line.as_bytes()), Err(Unreadable));
    }
    assert_eq!(super::read(b"{ foo: 1 }\n"), Ok(None));
    let quoted = ",[{".repeat(PARTS_AT_MOST);
    let quoted = format!(r#"{{"method":"m","params":"{quoted}"}}"#);
    assert!(
        matches!(read(quoted.as_bytes()), Some(Heard::Told { params, .. }) if params.is_string())
    );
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
    for line in [
        &b"starting up"[..],
        b"[1]",
        b"{}",
        br#"{"method":7,"id":1}"#,
    ] {
        assert_eq!(read(line), None);
    }
}
