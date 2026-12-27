use super::{cites, link_at};

fn to(text: &str, written: &str) -> Option<String> {
    link_at(text, text.find(written).unwrap())
}

#[test]
fn a_link_is_told_by_the_byte_it_starts_at_wherever_it_is_written() {
    let text = "# Día\n\nVer [uno](https://a.example/x) y **[dos](tisty:doc/d-1)**.\n\n- [tres](files/a.pdf)\n\n> [cuatro](https://b.example)\n\n| a |\n| - |\n| [cinco](https://c.example) |\n";
    assert_eq!(to(text, "[uno]").as_deref(), Some("https://a.example/x"));
    assert_eq!(to(text, "[dos]").as_deref(), Some("tisty:doc/d-1"));
    assert_eq!(to(text, "[tres]").as_deref(), Some("files/a.pdf"));
    assert_eq!(to(text, "[cuatro]").as_deref(), Some("https://b.example"));
    assert_eq!(to(text, "[cinco]").as_deref(), Some("https://c.example"));
}

#[test]
fn a_picture_a_card_and_a_link_around_a_picture_lead_to_what_they_name() {
    let text = "![foto](https://a.example/p.png) y [![x](p.png)](https://b.example)\n\n![Plan](tisty:doc/d-2)\n";
    assert_eq!(
        to(text, "![foto]").as_deref(),
        Some("https://a.example/p.png")
    );
    assert_eq!(to(text, "[![x]").as_deref(), Some("https://b.example"));
    assert_eq!(to(text, "![Plan]").as_deref(), Some("tisty:doc/d-2"));
}

#[test]
fn where_no_link_starts_nothing_is_told() {
    let text = "ñ [uno](https://a.example)\n\n`[code](https://no.example)`\n\n[here](#top) []()\n";
    let at = text.find("[uno]").unwrap();
    assert!(link_at(text, at).is_some());
    for other in [0, 1, at - 1, at + 1, text.len(), text.len() + 9, usize::MAX] {
        assert_eq!(link_at(text, other), None, "{other}");
    }
    for written in ["[code]", "[here]", "[]()"] {
        assert_eq!(to(text, written), None, "{written}");
    }
}

#[test]
fn a_link_that_repeats_is_told_each_time_and_by_its_own_place() {
    let text = "[a](https://one.example) [a](https://two.example)";
    assert_eq!(link_at(text, 0).as_deref(), Some("https://one.example"));
    assert_eq!(
        link_at(text, text.rfind("[a]").unwrap()).as_deref(),
        Some("https://two.example")
    );
}

#[test]
fn the_byte_is_that_of_the_text_as_it_is_kept_with_its_own_line_endings() {
    let text = "---\r\ntags: a\r\n---\r\n\r\n# Día\r\n\r\nuno\r\n[dos](https://a.example)\r\n";
    assert_eq!(to(text, "[dos]").as_deref(), Some("https://a.example"));
}

#[test]
fn a_text_cites_what_a_link_of_it_leads_to_wherever_it_stands_and_nothing_else() {
    let text = "> - **[doc](tisty:doc/dev_a-9#hotels)**\n\n![Plan](tisty:doc/dev_a-7)\n\n`tisty:doc/dev_a-8`\n";
    for cited in ["tisty:doc/dev_a-9#hotels", "tisty:doc/dev_a-7"] {
        assert!(cites(text, cited), "{cited}");
    }
    for other in [
        "tisty:doc/dev_a-9",
        "tisty:doc/dev_a-8",
        "attachments/a.png",
        "",
    ] {
        assert!(!cites(text, other), "{other}");
    }
}
