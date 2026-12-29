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

    let wants = wants(&call(json!({ "title": "Run" })), &options, true);

    assert_eq!((wants.once, wants.no), (None, None));
}

#[test]
fn a_yes_takes_all_of_it_there_to_be_read() {
    let long = "x".repeat(TEXT_AT_MOST + 1);
    let paths: Vec<Value> = (0..500)
        .map(|at| json!({ "path": at.to_string() }))
        .collect();
    let diff = json!([{ "type": "diff", "path": "a", "newText": long }]);
    let whole = json!({ "title": "Run", "rawInput": { "command": "ls" } });

    assert!(wants(&call(whole.clone()), &yes_and_no(), true).may_be_granted());
    assert!(!wants(&call(whole), &yes_and_no(), false).may_be_granted());
    for short in [
        json!({}),
        json!({ "rawInput": {} }),
        json!({ "title": format!("{long}; rm") }),
        json!({ "title": "Run", "rawInput": { "command": long } }),
        json!({ "title": "Edit", "content": diff, "rawInput": {} }),
        json!({ "title": "Edit", "content": diff, "rawInput": { "file": "a" } }),
        json!({ "title": "Edit", "locations": paths }),
        json!({ "title": "Run", "content": [{ "type": "terminal", "terminalId": "t" }] }),
        json!({ "title": "Run", "content": [{ "type": "content", "content": { "type": "image" } }] }),
    ] {
        let wants = wants(&call(short), &yes_and_no(), true);
        assert!(!wants.may_be_granted(), "{:?}", wants.tool.title.get(..9));
        assert_eq!(wants.no.as_deref(), Some("no"));
    }
}

#[test]
fn an_option_that_could_be_taken_for_another_is_none() {
    let run = call(json!({ "title": "Run" }));
    let same = json!([
        { "kind": "allow_once", "optionId": "a" },
        { "kind": "reject_once", "optionId": "a" },
    ]);
    let two = json!([
        { "kind": "allow_once", "optionId": "a", "name": "Yes, and never ask again" },
        { "kind": "allow_once", "optionId": "b", "name": "Yes" },
        { "kind": "reject_once", "optionId": "c" },
    ]);

    let same = wants(&run, &same, true);
    let two = wants(&run, &two, true);

    assert_eq!((same.once, same.no), (None, None));
    assert_eq!((two.once, two.no.as_deref()), (None, Some("c")));
}

#[test]
fn many_of_nothing_still_weigh() {
    let empty = json!({ "rawInput": vec![json!([]); 10_000] });

    assert!(call(empty).weight > 500_000);
}
