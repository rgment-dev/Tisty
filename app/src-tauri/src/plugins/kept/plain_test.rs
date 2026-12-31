use super::*;

#[test]
fn the_mark_that_spells_hidden_text_is_spelled_itself() {
    assert_eq!(
        plain_to_see("⟨U+200B⟩".as_bytes()),
        "⟨U+27E8⟩U+200B⟩".as_bytes()
    );
    assert_eq!(plain_to_see("\u{200b}".as_bytes()), "⟨U+200B⟩".as_bytes());
}
