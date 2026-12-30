use super::*;

const LINE: &str = "@shared-style.md";
const FILE: &str = "GEMINI.md";

#[test]
fn a_line_is_written_or_adopted_as_each_case_says() {
    let cases: &[(&str, &str, Option<&str>)] = &[
        ("no file", "", Some("@shared-style.md\n")),
        (
            "words, no last line end",
            "## Notes\n- likes tea",
            Some("## Notes\n- likes tea\n@shared-style.md\n"),
        ),
        (
            "words and a last line end",
            "## Notes\n- likes tea\n",
            Some("## Notes\n- likes tea\n@shared-style.md\n"),
        ),
        (
            "crlf, no last line end",
            "## Notes\r\n- likes tea",
            Some("## Notes\r\n- likes tea\r\n@shared-style.md\r\n"),
        ),
        (
            "one crlf among lf",
            "One\nTwo\r\nThree\n",
            Some("One\nTwo\r\nThree\n@shared-style.md\r\n"),
        ),
        (
            "bom",
            "\u{feff}- likes tea\n",
            Some("\u{feff}- likes tea\n@shared-style.md\n"),
        ),
        (
            "already there",
            "- likes tea\n@shared-style.md\nMore\n",
            None,
        ),
        (
            "already there with spaces around",
            "  @shared-style.md  \n",
            None,
        ),
        (
            "only inside a code fence",
            "```\n@shared-style.md\n```\n",
            Some("```\n@shared-style.md\n```\n@shared-style.md\n"),
        ),
        (
            "inside a line of words",
            "See @shared-style.md now\n",
            Some("See @shared-style.md now\n@shared-style.md\n"),
        ),
        (
            "another line of ours",
            "- likes tea\n@tisty-rules.md\n",
            Some("- likes tea\n@tisty-rules.md\n@shared-style.md\n"),
        ),
        (
            "a longer name",
            "@shared-style.md.old\n",
            Some("@shared-style.md.old\n@shared-style.md\n"),
        ),
        (
            "a fence never closed",
            "```\ncode\n",
            Some("```\ncode\n@shared-style.md\n"),
        ),
    ];
    let one = piece(Kind::Line, LINE);
    for (case, before, after) in cases {
        let (now, left) = put(&one, FILE, before, LINE);
        assert_eq!(now, after.unwrap_or(before), "{case}");
        assert_eq!(left.made.is_some(), after.is_some(), "{case}");
        if left.made.is_some() {
            assert_eq!(take(&one, FILE, &now, &left), *before, "{case}");
        }
    }
}

#[test]
fn an_identical_line_that_was_there_is_never_changed_nor_taken() {
    let one = piece(Kind::Line, "export A=");
    let text = "export A=1\n";
    let (now, left) = put(&one, "rc.txt", text, "export A=1");
    assert_eq!((now.as_str(), &left.made), (text, &None));
    let path = Path::new("rc.txt");
    assert_eq!(
        one.put(path, text, Some(&left), "export A=2"),
        Err(Refused::NotOurs)
    );
    assert_eq!(one.take(path, text, &left), Err(Refused::NotOurs));
}

#[test]
fn a_different_line_of_the_person_is_foreign() {
    let one = piece(Kind::Line, "export A=");
    assert_eq!(
        one.put(Path::new("rc.txt"), "export A=0\n", None, "export A=1"),
        Err(Refused::Against(Against::Foreign))
    );
}

#[test]
fn a_line_edited_removed_or_doubled_by_hand_waits() {
    let one = piece(Kind::Line, "export A=");
    let path = Path::new("rc.txt");
    let (now, left) = put(&one, "rc.txt", "x\n", "export A=1");
    let edited = now.replace("A=1", "A=7");
    assert_eq!(
        one.put(path, &edited, Some(&left), "export A=2"),
        Err(Refused::Edited)
    );
    assert_eq!(one.take(path, &edited, &left), Err(Refused::Edited));
    assert_eq!(
        one.put(path, "x\n", Some(&left), "export A=2"),
        Err(Refused::Gone)
    );
    assert_eq!(one.take(path, "x\n", &left), Err(Refused::Gone));
    let twice = format!("{now}export A=1\n");
    assert_eq!(
        one.put(path, &twice, Some(&left), "export A=2"),
        Err(Refused::Against(Against::Repeated))
    );
    assert_eq!(
        one.take(path, &twice, &left),
        Err(Refused::Against(Against::Repeated))
    );
}

#[test]
fn a_line_changed_keeps_its_place_and_indentation() {
    let one = piece(Kind::Line, "export A=");
    let (now, left) = put(&one, "rc.txt", "x\r\n", "export A=1");
    let moved = now.replace("export A=1", "  export A=1") + "y\r\n";
    let (changed, _) = again(&one, "rc.txt", &moved, &left, "export A=2");
    assert_eq!(changed, "x\r\n  export A=2\r\ny\r\n");
}

#[test]
fn what_the_person_writes_around_a_line_stays_when_it_is_taken() {
    let one = piece(Kind::Line, "export A=");
    for (text, around, stays) in [
        (
            "x\n",
            "x\nbefore é\nexport A=1\nafter\n",
            "x\nbefore é\nafter\n",
        ),
        ("x\n", "x\nexport A=1\nafter", "x\nafter"),
        ("x", "x\nexport A=1\nafter\n", "x\nafter\n"),
        ("", "# mine\nexport A=1\n", "# mine\n"),
    ] {
        let (_, left) = put(&one, "rc.txt", text, "export A=1");
        assert_eq!(take(&one, "rc.txt", around, &left), stays, "{around:?}");
    }
}

#[test]
fn a_later_line_of_the_person_is_said_to_cover_ours_and_stays_when_ours_is_taken() {
    let one = piece(Kind::Line, "export A=");
    let (now, left) = put(&one, "rc.txt", "", "export A=1");
    let covered = format!("{now}export A=9\n");
    let found = one
        .find(Path::new("rc.txt"), &covered, Some(&left), "export A=1")
        .map(|one| one.against);
    assert_eq!(found, Ok(Some(Against::Covered)));
    assert_eq!(take(&one, "rc.txt", &covered, &left), "export A=9\n");
}

#[test]
fn words_that_are_not_one_line_of_that_start_are_refused() {
    let one = piece(Kind::Line, "export A=");
    for words in ["", "  ", "export B=1", "export A=1\nrm x"] {
        assert_eq!(
            one.put(Path::new("rc.txt"), "", None, words),
            Err(Refused::Unfit(Unfit::Words)),
            "{words:?}"
        );
    }
}

#[test]
fn a_line_written_by_hand_where_ours_was_is_not_ours() {
    let one = piece(Kind::Line, "export A=");
    let (now, left) = put(&one, "rc.txt", "x\n", "export A=1");
    let theirs = now.replace("A=1", "A=7");
    let (same, kept) = again(&one, "rc.txt", &theirs, &left, "export A=7");
    assert_eq!((same.as_str(), &kept.made), (theirs.as_str(), &None));
    assert_eq!(
        one.take(Path::new("rc.txt"), &theirs, &kept),
        Err(Refused::NotOurs)
    );
}

#[test]
fn a_line_that_would_hide_or_make_code_of_what_follows_is_refused_when_put_and_when_changed() {
    let one = piece(Kind::Line, "export A=");
    let path = Path::new("a.md");
    let (now, left) = put(&one, "a.md", "", "export A=1");
    for words in ["export A=<!--", "export A=1 <!-- x -->"] {
        for (text, known) in [("", None), (now.as_str(), Some(&left))] {
            assert_eq!(
                one.put(path, text, known, words),
                Err(Refused::Unfit(Unfit::Words)),
                "{words:?}"
            );
        }
    }
    for words in ["```", "```sh", "~~~", "~~~~ x", "<!--"] {
        let by = piece(Kind::Line, &words[..1]);
        assert_eq!(
            by.put(path, "", None, words),
            Err(Refused::Unfit(Unfit::Words)),
            "{words:?}"
        );
        let old = format!("{}x", &words[..1]);
        assert_eq!(
            by.put(path, &old, Some(&Left::earlier(old.as_str())), words),
            Err(Refused::Unfit(Unfit::Words)),
            "{words:?}"
        );
    }
}

#[test]
fn a_header_never_changes_closed_or_not() {
    let one = piece(Kind::Line, "tool:");
    let path = Path::new("a.md");
    let left = Left::earlier("tool: a");
    let refusal = Refused::Unfit(Unfit::Place);
    for (open, close) in [
        ("---\n", "---\n"),
        ("+++\n", "+++\n"),
        ("---\n", "...\n"),
        ("\n\n---\n", "---\n"),
        ("\u{feff}---\n\n", "---\n"),
        ("---\n", ""),
        ("+++\n", ""),
    ] {
        let held = format!("{open}tool: a\n{close}");
        assert_eq!(
            one.put(path, &held, Some(&left), "tool: b"),
            Err(refusal),
            "{held:?}"
        );
        assert_eq!(one.take(path, &held, &left), Err(refusal), "{held:?}");
        let other = format!("{open}a: 1\n{close}");
        match close.is_empty() {
            true => assert_eq!(one.put(path, &other, None, "tool: b"), Err(refusal)),
            false => {
                let text = format!("{other}\nbody\n");
                let (now, left) = put(&one, "a.md", &text, "tool: b");
                assert_eq!(take(&one, "a.md", &now, &left), text, "{now:?}");
            }
        }
    }
}
