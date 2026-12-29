use super::*;

fn read(said: &str) -> Pattern {
    Pattern::read(said).unwrap()
}

fn caught<'a>(pattern: &'a Pattern, value: &'a str) -> Option<Vec<(&'a str, &'a str)>> {
    pattern.caught(value)
}

#[test]
fn words_with_no_part_are_the_very_same_words() {
    let one = read("active");
    assert_eq!(caught(&one, "active"), Some(vec![]));
    for other in ["Active", "active ", "inactive", "activ", ""] {
        assert_eq!(caught(&one, other), None, "{other:?}");
    }
}

#[test]
fn a_part_takes_one_step_of_a_path_and_never_nothing() {
    let one = read("{who}/notes/{name}");
    assert_eq!(
        caught(&one, "ana/notes/garden"),
        Some(vec![("who", "ana"), ("name", "garden")])
    );
    for other in [
        "ana/notes/garden/spring.md",
        "ana/x/notes/garden",
        "/notes/garden",
        "ana/notes/",
        "ana/other/garden",
    ] {
        assert_eq!(caught(&one, other), None, "{other}");
    }
}

#[test]
fn only_the_part_that_asks_for_the_rest_takes_slashes() {
    let one = read("{who}/notes/{name}/{file...}");
    assert_eq!(
        caught(&one, "ana/notes/garden/2026/spring.md"),
        Some(vec![
            ("who", "ana"),
            ("name", "garden"),
            ("file", "2026/spring.md")
        ])
    );
    assert_eq!(caught(&one, "ana/notes/garden"), None);
}

// Leftmost for every part but the last is enough only because none crosses a slash: weighed against every way to cut.
#[test]
fn a_value_that_can_be_cut_to_fit_always_is() {
    fn any_way(parts: &[&str], opens: &str, value: &str) -> bool {
        let Some(left) = value.strip_prefix(opens) else {
            return false;
        };
        let Some((after, others)) = parts.split_first() else {
            return left.is_empty();
        };
        left.char_indices()
            .map(|(at, one)| at + one.len_utf8())
            .filter(|end| !left[..*end].contains('/'))
            .any(|end| any_way(others, after, &left[end..]))
    }
    let letters = ['a', '-', '/'];
    let values = (0..3usize.pow(6)).map(|n| {
        (0..6)
            .map(|at| letters[n / 3usize.pow(at) % 3])
            .collect::<String>()
    });
    let shapes = [
        ("{x}-{y}", "", vec!["-", ""]),
        ("{x}/{y}-", "", vec!["/", "-"]),
        ("a{x}-/{y}", "a", vec!["-/", ""]),
        ("{x}-{y}-{z}a", "", vec!["-", "-", "a"]),
    ];
    for value in values {
        for (said, opens, parts) in &shapes {
            assert_eq!(
                read(said).caught(&value).is_some(),
                any_way(parts, opens, &value),
                "{said} over {value}"
            );
        }
    }
}

#[test]
fn a_brace_of_the_text_is_written_twice() {
    let one = read("{{{who}}}");
    assert_eq!(caught(&one, "{ana}"), Some(vec![("who", "ana")]));
    assert_eq!(caught(&read("a}}b"), "a}b"), Some(vec![]));
}

#[test]
fn a_pattern_that_could_be_read_two_ways_is_refused() {
    for (said, why) in [
        ("", Unfit::Length),
        ("{who", Unfit::Brace),
        ("who}", Unfit::Brace),
        ("{}", Unfit::Name),
        ("{a b}", Unfit::Name),
        ("{a{b}", Unfit::Name),
        ("{a}{b}", Unfit::Together),
        ("{a}/{a}", Unfit::Repeated),
        ("{a...}/b", Unfit::RestNotLast),
        ("{a...}{b}", Unfit::RestNotLast),
    ] {
        assert_eq!(Pattern::read(said), Err(why), "{said}");
    }
    let many: Vec<String> = (0..=MOST_PARTS).map(|n| format!("{{p{n}}}")).collect();
    assert_eq!(Pattern::read(&many.join("/")), Err(Unfit::TooManyParts));
}

#[test]
fn a_part_named_in_two_fields_is_refused_as_one_of_them_would_be_lost() {
    let said = |json: &str| serde_json::from_str::<Wanted>(json);
    assert!(said(r#"{"a":"{x}","b":"{y}"}"#).is_ok());
    assert!(said(r#"{"a":"{x}","b":"{x}"}"#).is_err());
    assert!(said(r#"{"Status":"a","status":"b"}"#).is_err());
}

fn held(wanted: &str, header: &str) -> Option<BTreeMap<String, String>> {
    let wanted: Wanted = serde_json::from_str(wanted).unwrap();
    wanted.caught(&tisty_markdown::front::fields(&format!(
        "---\n{header}\n---\n"
    )))
}

#[test]
fn a_field_that_is_missing_or_empty_fits_nothing() {
    for wanted in [
        r#"{"for":"ana"}"#,
        r#"{"for":"{who}"}"#,
        r#"{"for":"{who...}"}"#,
    ] {
        assert_eq!(held(wanted, "other: ana"), None);
        assert_eq!(held(wanted, "for:"), None);
    }
}

#[test]
fn whole_words_hold_by_any_value_and_parts_only_when_one_value_alone_fits() {
    let team = r#"{"for":"{who}/team"}"#;
    assert!(held(r#"{"for":"leo"}"#, "for: [ana, leo]").is_some());
    assert_eq!(held(team, "For: [leo/team, urgent]").unwrap()["who"], "leo");
    assert_eq!(held(team, "for: [leo/team, mia/team]"), None);
    assert_eq!(held(team, "for: leo/team\nfor: mia/team"), None);
}

#[test]
fn a_field_may_ask_for_any_of_several_patterns_that_name_the_same_parts() {
    let either = r#"{"for":["{who}/team","club/{who}"]}"#;
    assert_eq!(held(either, "for: ana/team").unwrap()["who"], "ana");
    assert_eq!(held(either, "for: club/leo").unwrap()["who"], "leo");
    assert_eq!(held(either, "for: ana/alone"), None);
    assert!(held(r#"{"for":["ana","leo"]}"#, "for: leo").is_some());

    let read = |json: &str| serde_json::from_str::<Wanted>(json);
    for uneven in [
        r#"{"for":[]}"#,
        r#"{"for":["{who}/team","club"]}"#,
        r#"{"for":["{who}/team","club/{name}"]}"#,
        r#"{"for":["{who}/a","{who}/b"],"by":"{who}"}"#,
    ] {
        assert!(read(uneven).is_err(), "{uneven}");
    }
}
