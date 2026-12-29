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

#[test]
fn a_yes_for_always_is_never_kept() {
    let said = json!({ "toolCall": {}, "options": [
        { "kind": "allow_always", "optionId": "forever" },
        { "kind": "reject_always", "optionId": "never" },
    ] });
    let wants = wants(&said, None);
    assert_eq!(wants.once, None);
    assert_eq!(wants.no, None);
}
