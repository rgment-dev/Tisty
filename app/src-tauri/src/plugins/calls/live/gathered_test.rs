use std::cell::{Cell, RefCell};

use super::*;

fn same() -> impl Fn() -> Arc<State> {
    let state = Arc::new(State::default());
    move || Arc::clone(&state)
}

#[test]
fn every_page_comes_as_one() {
    let one = |_: Method, args: &Value| {
        Ok(match args["after"].as_str() {
            None => json!({ "items": [1, 2], "next": "2", "veiled": 1 }),
            Some("2") => json!({ "items": [3], "next": "3", "veiled": 2 }),
            _ => json!({ "items": [4], "next": null, "veiled": 0 }),
        })
    };
    let said = whole(Method::TasksList, &json!({}), &one, &same()).unwrap();
    assert_eq!(
        said,
        json!({ "items": [1, 2, 3, 4], "next": null, "veiled": 3 })
    );
}

#[test]
fn pages_of_two_moments_are_never_put_together() {
    let moved = Cell::new(0);
    let one = |_: Method, args: &Value| {
        moved.set(moved.get() + 1);
        Ok(match args["after"].is_null() {
            true => json!({ "items": [moved.get()], "next": "1" }),
            false => json!({ "items": [moved.get()], "next": null }),
        })
    };
    let still = Arc::new(State::default());
    let states = RefCell::new(vec![Arc::clone(&still), still]);
    let now = || states.borrow_mut().pop().unwrap_or_default();
    let said = whole(Method::TasksList, &json!({}), &one, &now);
    assert_eq!(said.unwrap()["items"], json!([1, 2]));
    let never = || Arc::new(State::default());
    let said = whole(Method::TasksList, &json!({}), &one, &never);
    assert_eq!(said.unwrap_err().why, Refused::Busy);
}

#[test]
fn a_page_that_leads_to_itself_ends() {
    let one = |_: Method, _: &Value| Ok(json!({ "items": [1], "next": "1" }));
    let said = whole(Method::TasksList, &json!({}), &one, &same());
    assert_eq!(said.unwrap_err().why, Refused::Failed);
}

#[test]
fn what_is_too_long_is_said_so_before_it_is_all_held() {
    let page = "x".repeat(1_000_000);
    let asked = Cell::new(0);
    let one = |_: Method, _: &Value| {
        asked.set(asked.get() + 1);
        Ok(json!({ "items": [page], "next": asked.get().to_string() }))
    };
    let said = whole(Method::TasksList, &json!({}), &one, &same());
    assert_eq!(said.unwrap_err().why, Refused::TooBig);
    assert!(asked.get() <= LONGEST_WHOLE / page.len() + 1);
}

#[test]
fn a_long_document_comes_whole_with_the_print_of_all_of_it() {
    let words = ["uno ", "dos"];
    let one = |method: Method, args: &Value| {
        Ok(match (method, args["after"].is_null()) {
            (Method::DocsListEntries, _) => json!({ "print": print_of_text("uno dos") }),
            (_, true) => {
                json!({ "body": { "text": words[0], "cut": true }, "next": "4", "print": null })
            }
            _ => json!({ "body": { "text": words[1], "cut": false }, "next": null, "print": null }),
        })
    };
    let said = whole(Method::DocsGet, &json!({ "id": "x" }), &one, &same()).unwrap();
    assert_eq!(said["body"], json!({ "text": "uno dos", "cut": false }));
    assert_eq!(said["print"], json!(print_of_text("uno dos")));
}

#[test]
fn what_is_drawn_is_what_the_document_says_now() {
    let drawn = RefCell::new(Vec::new());
    let one = |method: Method, args: &Value| {
        Ok(match method {
            Method::DocsListEntries => json!({ "print": "now" }),
            _ => {
                drawn.borrow_mut().push(args["print"].clone());
                json!({ "items": [], "next": null })
            }
        })
    };
    let args = json!({ "id": "x", "print": "long ago" });
    whole(Method::DocsDraw, &args, &one, &same()).unwrap();
    assert_eq!(drawn.into_inner(), [json!("now")]);
}
