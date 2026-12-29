use std::io::{BufReader, Cursor, repeat};

use super::*;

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
