use serde_json::json;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::things::LONGEST_LOOSE;
use tisty_plugin::record::Installed;

use super::*;
use crate::plugins::asking::letting::CONFIRMED;
use crate::plugins::door::pass::again;
use crate::plugins::door::pass::testing::{stands_without, talked};

fn html(text: &str) -> String {
    let said = drawn(&json!({ "text": text })).unwrap();
    said["html"].as_str().unwrap().to_owned()
}

fn holding(granted: &[&str]) -> Installed {
    let held: Vec<Value> = granted
        .iter()
        .map(|id| json!({ "id": id, "required": false, "reach": "everything" }))
        .collect();
    let record = json!({
        "id": "talker", "name": "Talker", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "reviewed", "declared": held, "granted": held,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

fn opens(who: &Installed) -> Result<Pass, Refused> {
    again(who)(Method::named(TextsOpenLink::NAME).unwrap())
}

fn asked(who: &Installed, args: &Value) -> Result<String, Fault> {
    opens(who)?;
    led(args)
}

#[test]
fn a_text_is_drawn_whole_with_its_headings_and_no_document_behind() {
    let said = html("# Trip\n\nBuy **stamps**\n\n- one\n- two\n");
    for one in ["Trip</h1>", "<strong>stamps</strong>", "<li"] {
        assert!(said.contains(one), "{one}: {said}");
    }
}

#[test]
fn any_plugin_draws_its_own_text_and_only_one_that_opens_things_follows_its_links() {
    let draws = Method::named(TextsDraw::NAME).unwrap();
    assert!(again(&holding(&[]))(draws).is_ok());

    let link = json!({ "text": "[a](https://example.org/a)", "link": 0 });
    let shut = asked(&holding(&["docs.read"]), &link).unwrap_err();
    assert_eq!(shut.why, Refused::Denied);
    let open = asked(&holding(&["ui.open"]), &link).unwrap();
    assert_eq!(open, "https://example.org/a");
}

#[test]
fn a_link_is_found_by_the_number_it_was_drawn_with() {
    let text = "Hi [a](https://example.org/a) and [b](tisty:doc/dev_a-0002)";
    let said = html(text);
    let at: Vec<u32> = said
        .split("data-link=\"")
        .skip(1)
        .map(|one| one.split('"').next().unwrap().parse().unwrap())
        .collect();
    let to = |link: u32| {
        asked(
            &holding(&["ui.open"]),
            &json!({ "text": text, "link": link }),
        )
    };
    let all: Vec<String> = at.iter().map(|one| to(*one).unwrap()).collect();
    assert_eq!(all, ["https://example.org/a", "tisty:doc/dev_a-0002"]);
    assert_eq!(to(1).unwrap_err().why, Refused::Missing);
    assert_eq!(to(u32::MAX).unwrap_err().why, Refused::Missing);
}

#[test]
fn a_text_whose_lines_end_as_in_windows_is_drawn_and_followed_alike() {
    let text = "# Trip\r\n\r\nSee [a](https://example.org/a)\r\n";
    let said = html(text);
    assert_eq!(said, html(&text.replace("\r\n", "\n")));
    let at = said.split("data-link=\"").nth(1).unwrap();
    let link: u32 = at.split('"').next().unwrap().parse().unwrap();
    let to = asked(
        &holding(&["ui.open"]),
        &json!({ "text": text, "link": link }),
    );
    assert_eq!(to.unwrap(), "https://example.org/a");
}

#[test]
fn a_page_written_in_the_text_keeps_nothing_that_runs_or_leads_out() {
    let said = html(concat!(
        "<img src=\"https://example.org/a.png\" onerror=\"go()\">\n\n",
        "<img src=\"attachments/a-1a2b3c4d.png\">\n\n<script>go()</script>\n",
    ));
    for one in ["src=", "example.org", "attachments", "go()", "<script"] {
        assert!(!said.contains(one), "{one}: {said}");
    }
}

#[test]
fn a_text_past_the_limit_an_empty_one_or_one_with_more_beside_it_is_refused() {
    for args in [
        json!({ "text": "a".repeat(LONGEST_LOOSE + 1) }),
        json!({ "text": "" }),
        json!({}),
        json!({ "text": "a", "id": "pc-1" }),
    ] {
        assert_eq!(drawn(&args).unwrap_err().why, Refused::Invalid);
    }
    assert!(drawn(&json!({ "text": "a".repeat(LONGEST_LOOSE) })).is_ok());
}

#[test]
fn only_an_address_of_the_web_or_of_mail_goes_to_the_browser() {
    for to in [
        "https://example.org/a?b=c",
        "http://example.org",
        "mailto:ana@example.org",
    ] {
        assert!(web(to).is_some(), "{to}");
    }
    for to in [
        "tisty://doc?id=pc-1",
        "tisty:doc/pc-1",
        "file:///C:/a",
        "javascript:go()",
        "attachments/a.pdf",
    ] {
        assert!(web(to).is_none(), "{to}");
    }
}

#[test]
fn following_a_link_ends_with_what_it_leans_on_and_with_nothing_else() {
    let room = tempfile::tempdir().unwrap();
    let mut who = holding(&["ui.open", CONFIRMED, "docs.read"]);
    who.id = "follows-in-a-text".to_owned();
    let pass = opens(&who).unwrap();
    assert!(stands_without(&pass, CONFIRMED));

    let session = talked(room.path(), &who.id);
    assert_eq!(pass.asks_first(&session), Ok(true));

    assert!(!stands_without(&pass, CONFIRMED));
    assert!(!stands_without(&pass, "ui.open"));
    assert!(stands_without(&pass, "docs.read"));

    who.granted.retain(|one| one.id != CONFIRMED);
    let shut = opens(&who).unwrap();
    assert_eq!(shut.asks_first(&session), Err(shut.lacks(CONFIRMED)));
}
