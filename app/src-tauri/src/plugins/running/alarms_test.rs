use super::*;

#[test]
fn a_name_is_shown_with_nothing_hidden_in_it() {
    let shown = Shown::from(Standing {
        alarm: "wa\u{202e}ter\nnow".to_owned(),
        every: None,
        next: None,
        off: false,
    });
    assert_eq!(shown.alarm, "wa\u{202e}ter\nnow");
    assert!(!shown.said.contains(['\u{202e}', '\n']), "{:?}", shown.said);
}
