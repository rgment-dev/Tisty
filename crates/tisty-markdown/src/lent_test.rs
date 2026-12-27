use super::*;
use crate::{Span, read};

fn drawn(text: &str) -> String {
    drawn_with(text, &Pictures::new())
}

fn drawn_with(text: &str, pictures: &Pictures) -> String {
    let doc = read(text);
    Stretch::of(&doc, 0..text.len()).unwrap().html(pictures)
}

fn leading(blocks: &[Block], found: &mut Vec<usize>) {
    for one in blocks {
        let goes = |one: &&Span| matches!(one.mark, Mark::Link { .. } | Mark::Image { .. });
        found.extend(one.spans.iter().filter(goes).map(|one| one.at.start));
        leading(&one.inner, found);
    }
}

fn numbers(html: &str) -> Vec<usize> {
    html.split("data-link=\"")
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap().parse().unwrap())
        .collect()
}

#[test]
fn a_link_says_where_it_is_written_and_never_where_it_goes() {
    let said = drawn("See [the site](https://example.org/a) now");
    assert!(
        said.contains("See <a data-link=\"4\">the site</a> now"),
        "{said}"
    );
    assert!(!said.contains("example.org"), "{said}");
}

#[test]
fn every_number_is_a_link_of_the_whole_document_in_any_line_ending() {
    let text = "# Ñandú\r\n\r\n[a](https://a.org)\r\n\r\n## Two\r\n\r\n> [!IDEA] pink\r\n> See [b][far] and https://c.org\r\n> ![d](https://d.org/d.png)\r\n\r\n- [e](tisty:task/01ARZ3NDEKTSV4RRFFQ69G5FAV)\r\n\r\n| x |\r\n|---|\r\n| [f](attachments/f-1a2b3c4d.pdf) |\r\n\r\n[far]: https://b.org\r\n";
    let doc = read(text);
    let mut all = Vec::new();
    leading(doc.blocks(), &mut all);
    let from = text.find("> [!IDEA]").unwrap();
    let rest = Stretch::of(&doc, from..text.len()).unwrap();

    let found = numbers(&rest.html(&Pictures::new()));

    assert_eq!(found.len(), 5);
    assert!(
        found.iter().all(|one| all.contains(one)),
        "{found:?} {all:?}"
    );
    assert_eq!(found[0], text.find("[b][far]").unwrap());
}

#[test]
fn a_place_in_the_document_and_a_footnote_have_no_number() {
    let said = drawn("[up](#top) and [nowhere]() and it[^1]\n\n[^1]: Why\n");
    assert!(!said.contains("<a"), "{said}");
    assert!(!said.contains(" id="), "{said}");
    assert!(said.contains("<sup class=\"fnref\">1</sup>"), "{said}");
}

#[test]
fn a_picture_brought_is_drawn_and_any_other_is_a_link_with_its_words() {
    let here = Pictures::from([("a.png".to_owned(), "data:image/png;base64,AA".to_owned())]);
    let said = drawn_with("![One](a.png) ![](attachments/two.mp4)", &here);
    assert!(
        said.contains("<img src=\"data:image/png;base64,AA\" alt=\"One\">"),
        "{said}"
    );
    assert!(said.contains("<a data-link=\"14\">two.mp4</a>"), "{said}");
}

#[test]
fn a_picture_inside_a_link_never_nests_another() {
    let said = drawn("[![Map](map.png)](https://example.org)");
    assert!(
        said.contains("<a data-link=\"0\"><span>Map</span></a>"),
        "{said}"
    );
    let here = Pictures::from([("map.png".to_owned(), "data:image/png;base64,AA".to_owned())]);
    let said = drawn_with("[![Map](map.png)](https://example.org)", &here);
    assert!(said.contains("<a data-link=\"0\"><img src="), "{said}");
}

#[test]
fn a_cited_task_shows_the_words_of_the_document_and_not_its_id() {
    let said = drawn("![Buy paint](tisty:task/01ARZ3NDEKTSV4RRFFQ69G5FAV)");
    assert!(said.contains("<a data-link=\"0\">Buy paint</a>"), "{said}");
    assert!(!said.contains("01ARZ3"), "{said}");
}

#[test]
fn an_address_of_no_known_kind_is_words() {
    let said = drawn("[run](javascript:alert(1)) ![x](javascript:alert(1))");
    assert!(!said.contains("<a"), "{said}");
    assert!(!said.contains("javascript"), "{said}");
}

#[cfg(feature = "html")]
#[test]
fn tags_of_the_document_s_own_lead_nowhere() {
    let said = drawn(
        "<div><a href=\"https://a.org\">go</a><img src=\"https://b.org/b.png\" alt=\"seen\"><blockquote cite=\"https://c.org\">q</blockquote></div>",
    );
    assert!(said.contains("go"), "{said}");
    assert!(said.contains("seen"), "{said}");
    assert!(!said.contains(".org"), "{said}");
}

#[test]
fn a_note_is_what_it_holds_without_its_box() {
    let text = "> [!IDEA] pink\n> Buy **stamps**\n";
    let doc = read(text);
    let note = Stretch::of(&doc, 0..text.len()).unwrap().unboxed();
    let said = note.html(&Pictures::new());
    assert!(said.contains("Buy <strong>stamps</strong>"), "{said}");
    assert!(!said.contains("blockquote"), "{said}");
    assert!(!said.contains("pink"), "{said}");
}

#[test]
fn its_pictures_are_told_wherever_they_are() {
    let text = "![a](a.png)\n\n- ![b](b.png)\n\n| x |\n|---|\n| ![c](c.png) |\n";
    let doc = read(text);
    let all = Stretch::of(&doc, 0..text.len()).unwrap();
    assert_eq!(all.pictures(), ["a.png", "b.png", "c.png"]);
}

#[test]
fn a_stretch_that_cuts_a_letter_is_none() {
    let doc = read("ñ");
    assert!(Stretch::of(&doc, 0..1).is_none());
    assert!(Stretch::of(&doc, 0..9).is_none());
}

#[test]
fn a_picture_shown_as_a_file_is_a_link_and_is_never_asked_for() {
    let text = "![Plan](plan.png \"file\") ![Map](map.png)";
    let doc = read(text);
    let all = Stretch::of(&doc, 0..text.len()).unwrap();
    assert_eq!(all.pictures(), ["map.png"]);
    let here = Pictures::from([("plan.png".to_owned(), "data:image/png;base64,AA".to_owned())]);
    let said = all.html(&here);
    assert!(said.contains("<a data-link=\"0\">Plan</a>"), "{said}");
}
