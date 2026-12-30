use super::*;

const ENTRY: &str = "{\n      \"command\": \"old\"\n    }";
const NEW: &str = "{\n  \"command\": \"new\"\n}";
type Case<'a> = (Kind, &'a str, &'a str, &'a str, String, &'a [&'a str]);

fn listed(before: &str, after: &str) -> String {
    format!("{{\n  // mine\n  \"list\": [\n{before}    {ENTRY}{after}\n  ]\n}}\n")
}

#[test]
fn an_earlier_entry_is_changed_in_its_place_and_nothing_else_moves() {
    let one = piece(Kind::Item, "list");
    for text in [
        listed("    \"a\", // why\n", ",\n    \"b\""),
        listed("", ",\n    \"b\","),
        listed("    \"a\",\n", ""),
        listed("", ""),
        listed("", "").replace('\n', "\r\n"),
    ] {
        let (now, _) = again(&one, "a.json", &text, &Left::earlier(ENTRY), NEW);
        assert_eq!(now, text.replace("\"old\"", "\"new\""));
    }
    let key = piece(Kind::Key, "b");
    let text = "{ \"a\": 1, /* n */ \"b\": \"old\" }";
    let (now, _) = again(&key, "a.json", text, &Left::earlier("\"old\""), "\"new\"");
    assert_eq!(now, text.replace("old", "new"));
}

#[test]
fn an_earlier_entry_waits_when_it_was_edited_or_is_there_twice() {
    let one = piece(Kind::Item, "list");
    let path = Path::new("a.json");
    let left = Left::earlier(ENTRY);
    let edited = listed("", "").replace("old", "mine");
    assert_eq!(one.put(path, &edited, Some(&left), NEW), Err(Refused::Gone));
    assert_eq!(one.take(path, &edited, &left), Err(Refused::Gone));
    let twice = listed(&format!("    {ENTRY},\n"), "");
    let repeated = Refused::Against(Against::Repeated);
    assert_eq!(one.put(path, &twice, Some(&left), NEW), Err(repeated));
    assert_eq!(one.take(path, &twice, &left), Err(repeated));
    let key = piece(Kind::Key, "b");
    let left = Left::earlier("\"old\"");
    let text = "{\"b\": \"mine\"}";
    assert_eq!(
        key.put(path, text, Some(&left), "\"new\""),
        Err(Refused::Edited)
    );
    assert_eq!(key.take(path, text, &left), Err(Refused::Edited));
}

#[test]
fn taking_an_earlier_entry_removes_only_it_and_leaves_no_line_or_comma_of_its_own() {
    let mut wrong = Vec::new();
    let cases: &[Case] = &[
        (
            Kind::Item,
            "list",
            "a.json",
            ENTRY,
            listed("    \"a\", // why\n", ",\n    \"b\""),
            &["{\n  // mine\n  \"list\": [\n    \"a\", // why\n    \"b\"\n  ]\n}\n"],
        ),
        (
            Kind::Item,
            "list",
            "a.json",
            ENTRY,
            listed("", ",\n    \"b\""),
            &["{\n  // mine\n  \"list\": [\n    \"b\"\n  ]\n}\n"],
        ),
        (
            Kind::Item,
            "list",
            "a.json",
            ENTRY,
            listed("    \"a\",\n", ""),
            &[
                "{\n  // mine\n  \"list\": [\n    \"a\"\n  ]\n}\n",
                "{\n  // mine\n  \"list\": [\n    \"a\",\n  ]\n}\n",
            ],
        ),
        (
            Kind::Item,
            "list",
            "a.json",
            "\"old\"",
            "{\"list\": [\"a\", \"old\"]}".to_owned(),
            &["{\"list\": [\"a\"]}"],
        ),
        (
            Kind::Key,
            "b",
            "a.json",
            "\"old\"",
            "{\n  \"a\": 1,\n  \"b\": \"old\"\n}\n".to_owned(),
            &["{\n  \"a\": 1\n}\n", "{\n  \"a\": 1,\n}\n"],
        ),
    ];
    for (kind, at, file, old, text, stays) in cases {
        let back = piece(*kind, at).take(Path::new(file), text, &Left::earlier(*old));
        if !back.as_ref().is_ok_and(|one| stays.contains(&one.as_str())) {
            wrong.push(format!("{text:?} gave {back:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
