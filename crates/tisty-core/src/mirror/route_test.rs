use super::*;

fn way(pattern: &str, parts: &[(&str, &str)]) -> Result<PathBuf, Astray> {
    let parts = parts
        .iter()
        .map(|(name, said)| (name.to_string(), said.to_string()));
    laid(pattern, &parts.collect())
}

#[test]
fn a_pattern_takes_its_parts() {
    let parts = [("who", "ana"), ("name", "notes"), ("rest", "a/b.md")];
    assert_eq!(
        way("{who}/kept/{name}.md", &parts).unwrap(),
        PathBuf::from_iter(["ana", "kept", "notes.md"])
    );
    assert_eq!(
        way("{name}/{rest...}", &parts).unwrap(),
        PathBuf::from_iter(["notes", "a", "b.md"])
    );
    assert_eq!(
        way("{{{who}}}.md", &parts).unwrap(),
        PathBuf::from("{ana}.md")
    );
}

#[test]
fn a_part_never_climbs_out_nor_becomes_another_file() {
    let bad = [
        "",
        ".",
        "..",
        "a/b",
        "a\\b",
        "/a",
        "C:",
        "a:b",
        "CON",
        "nul.txt",
        "com1",
        "COM\u{b9}.md",
        "lpt\u{b3}",
        "conin$",
        "a.",
        "a ",
        " a",
        "PROGRA~1",
        "a\u{202e}b",
        "a\u{0}b",
        "a?",
        "a\nb",
    ];
    for value in bad {
        assert!(
            matches!(way("{x}", &[("x", value)]), Err(Astray::Step(_))),
            "{value:?}"
        );
    }
    for value in ["../a", "a/../b", "a//b", "/a", "a/", "a/CON"] {
        assert!(way("{x...}", &[("x", value)]).is_err(), "{value:?}");
    }
    assert!(way("{x}", &[("x", &"a".repeat(241))]).is_err());
}

#[test]
fn a_pattern_that_does_not_close_or_names_nobody_is_told() {
    assert_eq!(way("{x", &[("x", "a")]), Err(Astray::Pattern));
    assert_eq!(way("x}", &[]), Err(Astray::Pattern));
    assert_eq!(way("{y}", &[("x", "a")]), Err(Astray::Without("y".into())));
    assert_eq!(way("", &[]), Err(Astray::Step(String::new())));
}

#[test]
fn names_people_use_are_let_through() {
    for name in [
        "Mi día.md",
        "\u{26a0}\u{fe0f} Riesgos.md",
        "日記.md",
        ".hidden",
        "a~b.md",
        "v1.2 (final).md",
        "backup~10 notes.md",
    ] {
        assert_eq!(way("{x}", &[("x", name)]).unwrap(), PathBuf::from(name));
    }
}
