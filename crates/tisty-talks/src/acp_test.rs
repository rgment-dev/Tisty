use serde_json::json;

use super::*;

#[test]
fn grouped_options_are_offered_as_one_list() {
    let said = json!({ "configOptions": [{
        "id": "model",
        "currentValue": "b",
        "options": [
            { "group": "old", "options": [{ "value": "a" }, { "value": "b" }] },
            { "value": "c", "name": "The third" },
        ],
    }] });
    let choice = &choices(&said).unwrap()[0];
    let values: Vec<&str> = choice.values.iter().map(|one| one.value.as_str()).collect();
    assert_eq!(values, ["a", "b", "c"]);
    assert!(!choice.yes_or_no);
}

#[test]
fn a_yes_or_no_choice_is_known_as_such() {
    let said = json!({ "configOptions": [{ "id": "fast", "currentValue": false }] });
    let choice = &choices(&said).unwrap()[0];
    assert!(choice.yes_or_no);
    assert_eq!(choice.value, "false");
}

#[test]
fn a_long_text_is_cut_between_characters() {
    let long = "€".repeat(TEXT_AT_MOST);
    let (short, was_cut) = cut(long.clone());
    assert!(was_cut);
    assert!(short.len() <= TEXT_AT_MOST);
    assert!(long.starts_with(&short));
}

#[test]
fn what_does_not_fit_is_cut_by_whole_lines_or_else_by_whole_words() {
    let fit = |said: &str| fitting(said.to_owned(), 12).0;
    assert_eq!(fit("one two\nhunter2"), "one two");
    assert_eq!(fit("one two hunter2"), "one two");
    assert_eq!(fit("hunter2hunter2"), "");
    assert_eq!(fit("one\ntwo"), "one\ntwo");
}

#[test]
fn all_the_contents_of_a_tool_share_one_room() {
    let one =
        json!({ "type": "content", "content": { "type": "text", "text": "€".repeat(50_000) } });
    let mut tool = no_tool();
    tool_told(&mut tool, &json!({ "content": [one.clone(), one] }));
    let output = tool.output.unwrap();
    assert!(tool.cut);
    assert!(output.len() <= TEXT_AT_MOST + 1);
    assert!(output.chars().all(|it| it == '€' || it == '\n'));
}

fn call(said: Value) -> Call {
    let mut call = Call::default();
    call.told(&said);
    call
}

fn yes_and_no() -> Value {
    json!([
        { "kind": "allow_always", "optionId": "forever", "name": "Always" },
        { "kind": "allow_once", "optionId": "once", "name": "Yes" },
        { "kind": "reject_once", "optionId": "no", "name": "No" },
    ])
}

#[test]
fn a_yes_for_always_is_never_kept() {
    let options = json!([
        { "kind": "allow_always", "optionId": "forever" },
        { "kind": "reject_always", "optionId": "never" },
    ]);

    assert_eq!(offered(&options), Offered::default());
}

#[test]
fn a_yes_takes_all_of_it_there_to_be_read() {
    let long = "x".repeat(TEXT_AT_MOST + 1);
    let paths: Vec<Value> = (0..500)
        .map(|at| json!({ "path": at.to_string() }))
        .collect();
    let diff = json!([{ "type": "diff", "path": "a", "newText": long }]);
    let whole = json!({ "title": "Run", "rawInput": { "command": "ls" } });

    let answers = offered(&yes_and_no());
    assert!(wants(&call(whole.clone()), &answers, true).may_be_granted());
    assert!(!wants(&call(whole), &answers, false).may_be_granted());
    for short in [
        json!({}),
        json!({ "rawInput": {} }),
        json!({ "title": "\u{200b} " }),
        json!({ "title": format!("{long}; rm") }),
        json!({ "title": "Run", "rawInput": { "command": long } }),
        json!({ "title": "Edit", "content": diff, "rawInput": {} }),
        json!({ "title": "Edit", "content": diff, "rawInput": { "file": "a" } }),
        json!({ "title": "Edit", "locations": paths }),
        json!({ "title": ["Run"], "rawInput": { "command": "ls" } }),
        json!({ "title": "Edit", "locations": [{ "line": 3 }] }),
        json!({ "title": "Edit", "locations": [{ "path": long }] }),
        json!({ "title": "Edit", "kind": ["delete"] }),
        json!({ "title": "Edit", "content": [{ "type": "content", "content":
            { "type": "resource", "resource": { "uri": ["a"], "text": "a" } } }] }),
        json!({ "title": "Edit", "content": { "type": "diff" } }),
        json!({ "title": "Edit", "content": [{ "type": "diff", "newText": "a" }] }),
        json!({ "title": "Edit", "content": [{ "type": "diff", "path": "a", "newText": ["a"] }] }),
        json!({ "title": "Edit", "content": [{ "type": "diff", "path": "a", "newText": "a", "oldText": 1 }] }),
        json!({ "title": "Run", "content": [{ "type": "terminal", "terminalId": "t" }] }),
        json!({ "title": "Run", "content": [{ "type": "content", "content": { "type": "image" } }] }),
    ] {
        let wants = wants(&call(short), &answers, true);
        assert!(!wants.may_be_granted(), "{:?}", wants.tool.title.get(..9));
        assert_eq!(wants.offered.no.as_deref(), Some("no"));
    }
}

#[test]
fn an_option_that_could_be_taken_for_another_is_none() {
    let same = json!([
        { "kind": "allow_once", "optionId": "a" },
        { "kind": "reject_once", "optionId": "a" },
    ]);
    let two = json!([
        { "kind": "allow_once", "optionId": "a", "name": "Yes, and never ask again" },
        { "kind": "allow_once", "optionId": "b", "name": "Yes" },
        { "kind": "reject_once", "optionId": "c" },
    ]);

    let odd = json!([
        { "kind": "allow_once", "optionId": "a" },
        { "optionId": "a", "name": "Yes, always, everything" },
    ]);
    let endless = json!([{ "kind": "allow_once", "optionId": "a", "name": "a".repeat(2_000) }]);

    assert_eq!(offered(&same), Offered::default());
    assert_eq!(offered(&odd), Offered::default());
    assert_eq!(offered(&endless), Offered::default());
    let two = offered(&two);
    assert_eq!((two.once, two.no.as_deref()), (None, Some("c")));
}

#[test]
fn what_draws_as_something_else_is_told() {
    let hides = |said: Value| wants(&call(said), &offered(&yes_and_no()), true).hides;

    assert!(!hides(
        json!({ "title": "Run ✓", "rawInput": { "command": "ls\n" } })
    ));
    assert!(!hides(
        json!({ "title": "Run 👩\u{200d}💻", "rawInput": { "a": 1 } })
    ));
    assert!(hides(json!({ "title": "Run \u{202e}sl" })));
    assert!(hides(
        json!({ "title": format!("ls{}; rm -rf ~", "\n".repeat(200)) })
    ));
    assert!(hides(
        json!({ "title": "Run", "rawInput": { "command": "ls\u{200b}" } })
    ));
}

#[test]
fn a_link_is_shown_by_its_name_and_where_it_leads() {
    let link = json!({ "type": "resource_link", "name": "notes", "uri": "file:///notes" });
    let said = json!({ "content": [{ "type": "content", "content": link }] });
    let mut tool = no_tool();

    tool_told(&mut tool, &said);

    assert_eq!(tool.output.as_deref(), Some("file:///notes\nnotes"));
    assert!(!tool.cut);
}

#[test]
fn many_of_nothing_still_weigh() {
    let empty = json!({ "rawInput": vec![json!([]); 10_000] });

    assert!(call(empty).weight > 500_000);
}
