use super::*;
use crate::{Block, Mark, Span, read};

fn drawn(text: &str) -> String {
    let doc = read(text);
    Stretch::of(&doc, 0..text.len()).unwrap().html()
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

    let found = numbers(&rest.html());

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
fn a_picture_is_a_link_that_says_which_file_it_is_for_whoever_draws_the_page() {
    let said = drawn("![One](a.png) ![](attachments/two.mp4)");
    assert!(
        said.contains("<a data-link=\"0\" data-to=\"a.png\" data-file>One</a>"),
        "{said}"
    );
    assert!(
        said.contains("<a data-link=\"14\" data-to=\"attachments/two.mp4\" data-file>two.mp4</a>"),
        "{said}"
    );
    assert!(!said.contains("<img"), "{said}");
}

#[test]
fn a_picture_inside_a_link_never_nests_another() {
    let said = drawn("[![Map](map.png)](https://example.org)");
    assert!(
        said.contains("<a data-link=\"0\"><span data-to=\"map.png\" data-file>Map</span></a>"),
        "{said}"
    );
    assert!(!said.contains("example.org"), "{said}");
}

#[test]
fn a_cited_task_shows_the_words_of_the_document_and_not_its_id() {
    let said = drawn("![Buy paint](tisty:task/01ARZ3NDEKTSV4RRFFQ69G5FAV)");
    assert!(
        said.contains(
            "<a data-link=\"0\" data-to=\"tisty:task/01ARZ3NDEKTSV4RRFFQ69G5FAV\" data-file>Buy paint</a>"
        ),
        "{said}"
    );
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
    let said = note.html();
    assert!(said.contains("Buy <strong>stamps</strong>"), "{said}");
    assert!(!said.contains("blockquote"), "{said}");
    assert!(!said.contains("pink"), "{said}");
}

#[test]
fn a_stretch_that_cuts_a_letter_is_none() {
    let doc = read("ñ");
    assert!(Stretch::of(&doc, 0..1).is_none());
    assert!(Stretch::of(&doc, 0..9).is_none());
}

#[test]
fn a_picture_written_as_a_file_says_it_stays_a_card() {
    let said = drawn("![Plan](plan.png \"file\")");
    assert!(
        said.contains("<a data-link=\"0\" data-to=\"plan.png\" data-file=\"card\">Plan</a>"),
        "{said}"
    );
}

#[test]
fn where_a_picture_is_cannot_break_out_of_its_attribute() {
    let said = drawn("![a](<a\"b&c.png>)");
    assert!(
        said.contains("data-to=\"a&quot;b&amp;c.png\" data-file>a</a>"),
        "{said}"
    );
}

#[test]
fn a_widget_of_a_lent_stretch_says_where_its_fence_begins_and_no_other_fence_does() {
    let text = "# T\n\n```widget\n{\"a\":1}\n```\n\n```js\nx\n```\n";
    let said = drawn(text);
    let from = text.find("```widget").unwrap();
    assert!(
        said.contains(&format!("<figure class=\"code\" data-widget=\"{from}\">")),
        "{said}"
    );
    assert_eq!(said.matches("data-widget").count(), 1, "{said}");
    let page = crate::page::html(&read(text));
    assert!(!page.contains("data-widget"), "{page}");
    assert_eq!(
        crate::diagrams::widget_at(text, from).as_deref(),
        Some("{\"a\":1}\n")
    );
    assert_eq!(
        crate::diagrams::widget_at(text, text.find("```js").unwrap()),
        None
    );
}

#[test]
fn a_link_to_a_document_says_which_one_for_whoever_draws_the_page() {
    let said = drawn("[Trips](tisty:doc/dev_a-0002#hotels)");
    assert!(
        said.contains("<a data-link=\"0\" data-to=\"tisty:doc/dev_a-0002#hotels\">Trips</a>"),
        "{said}"
    );
    assert!(!said.contains("href"), "{said}");
}

#[test]
fn a_link_to_the_web_or_to_a_task_says_nothing_of_where_it_goes() {
    for to in [
        "https://example.org/a",
        "tisty:task/01ARZ3NDEKTSV4RRFFQ69G5FAV",
    ] {
        let said = drawn(&format!("[there]({to})"));
        assert!(said.contains("<a data-link=\"0\">there</a>"), "{said}");
        assert!(!said.contains("data-to"), "{said}");
    }
}

#[test]
fn what_a_stretch_links_to_is_what_its_document_cites_with_a_label_defined_twice() {
    let text = "## 3\n\n[a][1]\n\n[1]: tisty:doc/x-1\n\n## 4\n\n[b][1]\n\n[1]: tisty:doc/x-2\n";
    let doc = crate::read(text);
    let html = |at| Stretch::of(&doc, at).unwrap().html();
    let fourth = text.find("## 4").unwrap();
    for drawn in [html(0..fourth), html(fourth..text.len())] {
        let to = drawn.split("data-to=\"").nth(1).unwrap();
        let to = to.split('"').next().unwrap();
        assert!(crate::cites(text, to), "{to}");
    }
}
