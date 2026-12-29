use tisty_markdown::front::{Put, fields, inner, with_put, written};

fn put_in(text: &str, key: &str, put: Option<Put>) -> String {
    with_put(text, |one| one.eq_ignore_ascii_case(key), key, put.as_ref())
}

fn said_of(text: &str, key: &str) -> Option<Vec<String>> {
    let found = fields(text).into_iter().find(|one| one.key == key)?;
    Some(found.values)
}

#[test]
fn a_property_said_again_takes_every_line_it_had_and_touches_no_other() {
    let head = "---\ntitle: Trip\nwho:\n  - Ana\n  - Luis\n# mine\nnote: >\n  long\n\n  words\nplaces:\n- Rome\n- Paris\nlast: 1\n---\n\n# Trip\n\nWords.\n";
    let cases = [
        ("who", "who:\n  - Ana\n  - Luis\n"),
        ("places", "places:\n- Rome\n- Paris\n"),
        ("title", "title: Trip\n"),
        ("last", "last: 1\n"),
    ];
    for (key, lines) in cases {
        let one = put_in(head, key, Some(Put::Words("Eva".into())));
        assert_eq!(one, head.replace(lines, &format!("{key}: Eva\n")));
        assert_eq!(put_in(head, key, None), head.replace(lines, ""), "{key}");
    }
    let note = put_in(head, "note", None);
    assert!(
        !note.contains("long") && !note.contains("  words"),
        "{note}"
    );
    assert!(note.ends_with("places:\n- Rome\n- Paris\nlast: 1\n---\n\n# Trip\n\nWords.\n"));
    let new = put_in(head, "due", Some(Put::Bare("3".into())));
    assert_eq!(new, head.replace("last: 1\n", "last: 1\ndue: 3\n"));
}

#[test]
fn whatever_is_put_reads_back_the_same() {
    let odd = [
        "Ana",
        "a, b",
        "[x]",
        "{y}",
        "true",
        "3",
        "- a",
        "a: b",
        "it's",
        "say \"hi\"",
        "C:\\x \"y\" 'z'",
        "#tag",
        "",
        " padded ",
        "ñandú 🌱",
        "null",
        "@x",
        "a # b",
        "---",
        "...",
    ];
    for one in odd {
        let whole = put_in("Words.\n", "it", Some(Put::Words(one.into())));
        let read = said_of(&whole, "it").unwrap_or_default().concat();
        assert_eq!(read, one, "{whole}");
        assert!(whole.ends_with("---\nWords.\n"), "{whole}");
    }
    let several: Vec<String> = odd
        .iter()
        .filter(|one| !one.is_empty())
        .map(|one| (*one).to_owned())
        .collect();
    let whole = put_in(
        "---\na: 1\n---\n",
        "it",
        Some(Put::Several(several.clone())),
    );
    assert_eq!(said_of(&whole, "it"), Some(several), "{whole}");
    assert_eq!(said_of(&whole, "a"), Some(vec!["1".into()]));
    let none = put_in("---\na: 1\n---\n", "it", Some(Put::Several(Vec::new())));
    assert_eq!(said_of(&none, "it"), Some(Vec::new()));
}

#[test]
fn the_ends_of_the_lines_the_mark_and_a_block_left_empty_are_minded() {
    let whole = put_in(
        "\u{feff}Words.\r\nMore.\r\n",
        "a",
        Some(Put::Words("b".into())),
    );
    assert_eq!(whole, "\u{feff}---\r\na: b\r\n---\r\nWords.\r\nMore.\r\n");
    assert_eq!(put_in(&whole, "a", None), "\u{feff}Words.\r\nMore.\r\n");
    assert_eq!(put_in("Words.\n", "a", None), "Words.\n");
    let twice = "---\nA: 1\nb: 2\na: 3\n---\n";
    assert_eq!(
        put_in(twice, "a", Some(Put::Bare("4".into()))),
        "---\na: 4\nb: 2\n---\n"
    );
}

#[test]
fn the_block_the_words_begin_with_is_found_under_the_documents_own() {
    let text = "---\ntitle: x\n---\n\n---\nname: trip\n---\n\nWords.\n";
    let at = inner(text).unwrap();
    assert!(text[at..].starts_with("---\nname"));
    assert_eq!(inner("---\nname: trip\n---\n\nWords.\n"), None);
    assert_eq!(inner("Words.\n"), None);
}

#[test]
fn what_is_put_is_read_as_it_was_meant() {
    let words = [
        "Ana",
        "3",
        "true",
        "007",
        "1.10",
        "2026-12-29",
        "a: b",
        "[x]",
        "it's",
        "say \"hi\"",
        "",
        "|",
        "- a",
        "a, b",
        "null",
    ];
    let mut all: Vec<Put> = words.iter().map(|one| Put::Words((*one).into())).collect();
    all.extend(["3", "-2.5", "0", "true", "false"].map(|one| Put::Bare(one.into())));
    all.push(Put::Several(Vec::new()));
    all.push(Put::Several(
        words[..10].iter().map(|one| (*one).into()).collect(),
    ));
    for put in all {
        let whole = put_in("---\nz: 1\n---\nWords.\n", "it", Some(put.clone()));
        let read = written(&whole).unwrap();
        assert_eq!(read.last(), Some(&("it".to_owned(), put)), "{whole}");
    }
}

#[test]
fn a_header_a_person_wrote_is_read_as_they_meant_it() {
    let head = "---\n\"name\": Trip\n# mine\nlong: >\n  one\n  two\nkept: |-\n  one\n  two\nwho: [\"a, b\", c]\nwide: [a,\n  b]\nempty:\nplaces:\n- Rome\n-\ngoes: on\n  here\nversion: 1.10\nn: 4\nname: again\n---\n";
    let several = |all: &[&str]| Put::Several(all.iter().map(|one| (*one).into()).collect());
    let words = |one: &str| Put::Words(one.into());
    let wanted = [
        ("name", words("Trip")),
        ("long", words("one two")),
        ("kept", words("one\ntwo")),
        ("who", several(&["a, b", "c"])),
        ("wide", several(&["a", "b"])),
        ("empty", words("")),
        ("places", several(&["Rome", ""])),
        ("goes", words("on here")),
        ("version", words("1.10")),
        ("n", Put::Bare("4".into())),
    ];
    let wanted: Vec<(String, Put)> = wanted
        .into_iter()
        .map(|(key, put)| (key.into(), put))
        .collect();
    assert_eq!(written(head), Some(wanted));
    assert_eq!(written("Words.\n"), Some(Vec::new()));
    let description = "x".repeat(3000);
    assert!(written(&format!("---\nd: {description}\n---\n")).is_some());
    assert_eq!(
        written(&format!("---\nd: {}\n---\n", "x".repeat(20_000))),
        None
    );
}

#[test]
fn a_value_of_several_lines_keeps_the_ones_that_are_empty_or_start_with_a_mark() {
    let head = "---\nuse: >-\n  one\n  two\n\n  # Use\n  three\n\nkept: |\n  a\n    b\n\n  # c\n# mine\nlow:\n  -5 degrees\n---\n";
    let all = written(head).unwrap();
    let said: Vec<(&str, Put)> = all
        .iter()
        .map(|(key, put)| (key.as_str(), put.clone()))
        .collect();
    let words = |one: &str| Put::Words(one.into());
    assert_eq!(said[0], ("use", words("one two\n# Use three")));
    assert_eq!(said[1], ("kept", words("a\n  b\n\n# c")));
    assert_eq!(said[2], ("low", words("-5 degrees")));
    assert_eq!(written(&put_in(head, "use", None)).unwrap(), all[1..]);
    let hard = "---\na: |\n  x\n \u{a0}y\n---\n";
    assert_eq!(written(hard).unwrap()[0].1, words(" x\n\u{a0}y"));
}
