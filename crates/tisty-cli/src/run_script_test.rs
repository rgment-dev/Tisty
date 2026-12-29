use std::io::Write;

use super::Legible;

#[test]
fn a_terminal_gets_all_the_text_and_a_mark_for_what_is_none() {
    let mut shown = Legible::on(Vec::new());

    shown.write_all(b"Revisi\xa2n\nm\xc3").unwrap();
    shown.write_all(b"\xa1s\n").unwrap();

    let shown = String::from_utf8(shown.to).unwrap();
    assert_eq!(shown, "Revisi\u{fffd}n\nm\u{e1}s\n");
}
