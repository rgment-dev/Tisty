use super::*;

const FILE: &str = "notes.md";

fn rules() -> Piece {
    piece(Kind::Section, "Rules")
}

fn tried(one: &Piece, text: &str, words: &str) -> Result<(String, Left), Refused> {
    one.put(Path::new(FILE), text, None, words)
}

fn all_of(wrong: &[String]) {
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

fn lines_of(text: &str) -> Vec<&str> {
    text.trim_start_matches(BOM)
        .lines()
        .map(str::trim_end)
        .filter(|one| !one.is_empty())
        .collect()
}

#[test]
fn a_section_is_taken_only_by_the_kinds_of_markdown() {
    let one = rules();
    for file in ["a.md", "a.MARKDOWN", "a.mdc"] {
        assert_eq!(one.fits(Path::new(file)), Ok(()), "{file}");
    }
    for file in ["a.txt", "a.yaml", "a.sh", "a.json", "a"] {
        assert_eq!(one.fits(Path::new(file)), Err(Unfit::Format), "{file}");
    }
}

#[test]
fn a_missing_heading_is_added_at_the_end_with_the_line_ends_of_the_file() {
    for (text, after) in [
        ("", "## Rules\n\na\nb\n"),
        ("\u{feff}", "\u{feff}## Rules\n\na\nb\n"),
        ("# T\nbody\n", "# T\nbody\n\n## Rules\n\na\nb\n"),
        (
            "# T\r\nbody",
            "# T\r\nbody\r\n\r\n## Rules\r\n\r\na\r\nb\r\n",
        ),
        (
            "---\ntitle: x\n---\n",
            "---\ntitle: x\n---\n\n## Rules\n\na\nb\n",
        ),
        (
            "+++\ntitle = 1\n+++\n",
            "+++\ntitle = 1\n+++\n\n## Rules\n\na\nb\n",
        ),
    ] {
        let (now, left) = put(&rules(), FILE, text, "a\r\nb");
        assert_eq!(now, after);
        assert_eq!(take(&rules(), FILE, &now, &left), text);
    }
}

#[test]
fn every_shape_of_a_file_gets_its_very_bytes_back() {
    let mut wrong = Vec::new();
    for text in [
        "",
        "\u{feff}",
        "  \n\n",
        "\n",
        "one",
        "one\r\ntwo\n",
        "## Rules",
        "## Rules\n",
        "## Rules\n## Other\ntext\n",
        "## Rules\n\n\n## Other\n",
        "\u{feff}## Rules\r\n\r\n## Other\r\n",
        "## Other\nno last end",
        "---\ntitle: x\n---\n## Rules\n",
        "```\n## Rules\n```\n",
        "- item\n",
        "> quote",
        "| a |\n|---|\n| 1 |\n",
        "a[^1]\n\n[^1]: n\n",
        "see [x]\n\n[x]: http://a\n",
    ] {
        match tried(&rules(), text, "be kind") {
            Ok((now, left)) => match rules().take(Path::new(FILE), &now, &left) {
                Ok(back) if back == text && keeps(text, &now) => {}
                back => wrong.push(format!("{text:?} -> {now:?} -> {back:?}")),
            },
            Err(why) => wrong.push(format!("{why:?}: {text:?}")),
        }
    }
    all_of(&wrong);
}

#[test]
fn a_heading_of_any_depth_or_shape_is_found_under_its_name() {
    let mut wrong = Vec::new();
    for (at, head) in [
        ("Rules", "# Rules"),
        ("Rules", "#### Rules"),
        ("Rules", "##### Rules"),
        ("Rules", "###### Rules"),
        ("Rules", "## Rules ##"),
        ("Rules", "### Rules ###"),
        ("Rules", "Rules\n==="),
        ("Rules", "Rules\n---"),
        ("# Rules", "Rules\n==="),
        ("## Rules", "Rules\n---"),
        ("Rules", " ## Rules"),
        ("Rules", "   ## Rules"),
        ("### Rules", "### Rules"),
        ("## Rules ##", "## Rules"),
        ("Reglas é", "## Reglas é"),
        ("`code`", "## `code`"),
        ("[l](u)", "## [l](u)"),
        ("C#", "## C#"),
        ("a # b", "## a # b"),
        ("#Rules", "## #Rules"),
    ] {
        let text = format!("{head}\n\n# Zed\nmine\n");
        match tried(&piece(Kind::Section, at), &text, "ours") {
            Ok((now, left)) => {
                let expected = format!("{head}\n\nours\n\n# Zed\nmine\n");
                let back = piece(Kind::Section, at).take(Path::new(FILE), &now, &left);
                if now != expected || back.as_deref() != Ok(text.as_str()) {
                    wrong.push(format!("{at:?} {head:?} -> {now:?} -> {back:?}"));
                }
            }
            Err(why) => wrong.push(format!("{why:?}: {at:?} {head:?}")),
        }
    }
    all_of(&wrong);
}

#[test]
fn a_depth_that_is_asked_for_and_is_not_there_makes_a_heading_of_that_depth() {
    for (at, made) in [("# Rules", "# Rules"), ("###### Rules", "###### Rules")] {
        let (now, left) = put(&piece(Kind::Section, at), FILE, "## Rules\nmine\n", "ours");
        assert_eq!(now, format!("## Rules\nmine\n\n{made}\n\nours\n"));
        assert_eq!(
            take(&piece(Kind::Section, at), FILE, &now, &left),
            "## Rules\nmine\n"
        );
    }
}

#[test]
fn a_place_that_names_no_heading_is_refused() {
    let mut wrong = Vec::new();
    for at in [
        "", "#", "##", "# ", " a", "a ", "a\nb", "## ##", "#\tRules", "Rules #", "Rules ##",
    ] {
        let got = piece(Kind::Section, at).fits(Path::new(FILE));
        if got != Err(Unfit::At) {
            wrong.push(format!("{at:?} {got:?}"));
        }
    }
    all_of(&wrong);
}

#[test]
fn a_heading_that_is_not_one_of_the_file_is_not_the_section() {
    let mut wrong = Vec::new();
    for text in [
        "```\n## Rules\nsample\n```\n",
        "~~~\n## Rules\n~~~\n",
        "    ## Rules\n",
        "<!--\n## Rules\nhidden\n-->\n",
        "> ## Rules\n> quoted\n",
        "- ## Rules\n  listed\n",
        "<details>\n<summary>s</summary>\n\n## Rules\n\nfolded\n\n</details>\n",
        "---\n# Rules\na: 1\n---\n\nbody\n",
        "---\n## Rules\n---\n",
    ] {
        match tried(&rules(), text, "be kind") {
            Ok((now, _)) if now == format!("{text}\n## Rules\n\nbe kind\n") => {}
            got => wrong.push(format!("{text:?} -> {:?}", got.map(|one| one.0))),
        }
    }
    all_of(&wrong);
}

#[test]
fn a_heading_said_twice_takes_nothing() {
    for text in [
        "## Rules\n## Rules\n",
        "## Rules\n\n# Rules\n",
        "## Rules\n\na\n\n## Rules\n\nb\n",
    ] {
        assert!(tried(&rules(), text, "be kind").is_err(), "{text:?}");
    }
}

#[test]
fn words_the_person_had_under_the_heading_are_foreign_or_adopted() {
    let path = Path::new(FILE);
    for (text, words) in [
        ("## Rules\n\nbe kind\n\n## Other\n", "be kind"),
        ("## Rules\r\nbe kind\r\nalways\r\n", "be kind\nalways"),
        ("## Rules\n\n    code\n", "    code"),
    ] {
        assert_eq!(
            tried(&rules(), text, "be brief"),
            Err(Refused::Against(Against::Foreign))
        );
        let (now, left) = put(&rules(), FILE, text, words);
        assert_eq!((now.as_str(), &left.made), (text, &None));
        assert_eq!(
            rules().put(path, text, Some(&left), "be brief"),
            Err(Refused::NotOurs)
        );
        assert_eq!(rules().take(path, text, &left), Err(Refused::NotOurs));
    }
}

#[test]
fn a_section_edited_emptied_or_doubled_by_hand_waits() {
    let path = Path::new(FILE);
    let (now, left) = put(&rules(), FILE, "# T\n", "be kind");
    for (text, why) in [
        (now.replace("kind", "rude"), Refused::Edited),
        (now.replace("be kind", "mine\n\nbe kind"), Refused::Edited),
        (now.replace("be kind", ""), Refused::Gone),
        ("# T\n".to_owned(), Refused::Gone),
        (
            format!("{now}\n## Rules\n\nbe kind\n"),
            Refused::Against(Against::Repeated),
        ),
    ] {
        assert_eq!(
            rules().put(path, &text, Some(&left), "be brief"),
            Err(why),
            "{text:?}"
        );
        assert_eq!(rules().take(path, &text, &left), Err(why), "{text:?}");
    }
}

#[test]
fn words_that_would_hide_or_make_code_of_what_follows_are_refused_when_put_and_when_changed() {
    let path = Path::new(FILE);
    let (now, left) = put(&rules(), FILE, "# T\n", "a");
    let mut wrong = Vec::new();
    for open in [
        "```\ncode",
        "~~~\ncode",
        "text\n```",
        "````\n```",
        "<!--",
        "a <!-- b",
        "<!-- a --> <!--",
        "- <!--",
        "<pre>\nx",
        "<pre></pre>\n<pre>",
        "<script>\nx",
        "<style>\nx",
        "<textarea>\nx",
        "<?php",
        "<![CDATA[",
        "<!DOCTYPE",
    ] {
        for (text, known) in [("# T\n", None), (now.as_str(), Some(&left))] {
            let got = rules().put(path, text, known, open);
            if got != Err(Refused::Unfit(Unfit::Words)) {
                wrong.push(format!("{open:?} -> {:?}", got.map(|one| one.0)));
            }
        }
    }
    all_of(&wrong);
}

#[test]
fn words_that_close_all_they_open_go_in_change_and_come_out() {
    let start = "## Rules\n\n## Mine\n\nmine\n";
    let mut wrong = Vec::new();
    for words in [
        "```\ncode\n```",
        "~~~\ncode\n~~~",
        "<!-- a -->",
        "<pre>\nx\n</pre>",
        "<details>\n<summary>s</summary>\n\nx\n\n</details>",
        "    code\n\nafter",
        "  - a\n  - b",
        "| a |\n|---|\n| 1 |",
        "- [ ] a\n- b",
        "a[^1]\n\n[^1]: n",
        "### Sub\n\ntext\n\n#### Deeper",
    ] {
        let Ok((now, left)) = tried(&rules(), start, words) else {
            wrong.push(format!("refused: {words:?}"));
            continue;
        };
        let (changed, kept) = again(&rules(), FILE, &now, &left, "short");
        let (changed, kept) = again(&rules(), FILE, &changed, &kept, words);
        let back = take(&rules(), FILE, &changed, &kept);
        if changed != now || back != start || !now.contains(words) {
            wrong.push(format!("{words:?} -> {changed:?} -> {back:?}"));
        }
    }
    all_of(&wrong);
}

#[test]
fn words_with_a_heading_as_deep_or_higher_are_refused() {
    let mut wrong = Vec::new();
    for words in [
        "# Top",
        "## Same",
        "a\n## Same",
        "Title\n===",
        "x\n---",
        "a\n\n# Top",
    ] {
        for text in ["# T\n", "## Rules\n\n## Mine\n"] {
            if tried(&rules(), text, words).is_ok() {
                wrong.push(format!("{words:?} in {text:?}"));
            }
        }
    }
    all_of(&wrong);
}

#[test]
fn words_that_are_blank_or_break_a_line_alone_are_refused() {
    for words in ["", " ", "\n\n", "a\rb", "a\0b"] {
        assert_eq!(
            tried(&rules(), "", words),
            Err(Refused::Unfit(Unfit::Words)),
            "{words:?}"
        );
    }
}

#[test]
fn a_definition_that_would_turn_words_of_the_person_into_a_link_is_refused() {
    let path = Path::new(FILE);
    for text in [
        "see [x] here\n",
        "## Rules\n\n## Mine\n\nsee [x]\n",
        "a [^n] b\n",
    ] {
        let words = if text.contains("[^n]") {
            "[^n]: note"
        } else {
            "[x]: http://a"
        };
        assert!(tried(&rules(), text, words).is_err(), "{text:?}");
        let (now, left) = put(&rules(), FILE, text, "plain");
        assert!(
            rules().put(path, &now, Some(&left), words).is_err(),
            "{now:?}"
        );
    }
}

#[test]
fn a_file_of_the_person_left_open_is_not_written() {
    for text in [
        "```\nopen\n",
        "~~~\nopen\n",
        "<!-- open\n",
        "<pre>\nopen\n",
        "<script>\nopen\n",
        "---\nnever closed\n",
    ] {
        assert!(tried(&rules(), text, "be kind").is_err(), "{text:?}");
    }
}

#[test]
fn a_section_changed_leaves_the_sections_around_it() {
    let (now, left) = put(&rules(), FILE, "## Rules\n\n## Other\ntext\n", "a");
    let (changed, kept) = again(&rules(), FILE, &now, &left, "b\nc");
    assert_eq!(changed, now.replace("\na\n", "\nb\nc\n"));
    assert_eq!(
        take(&rules(), FILE, &changed, &kept),
        "## Rules\n\n## Other\ntext\n"
    );
}

#[test]
fn what_the_person_writes_elsewhere_stays_when_the_section_changes_and_goes() {
    let path = Path::new(FILE);
    let mut wrong = Vec::new();
    for text in ["# T\nbody\n", "# T\nbody", "# T\r\nbody\r\n", ""] {
        let end = if text.contains('\r') { "\r\n" } else { "\n" };
        let (now, left) = put(&rules(), FILE, text, "be kind");
        for above in [false, true] {
            for below in ["", "## Mine{}below{}", "{}## Mine{}below"] {
                let below = below.replace("{}", end);
                let mut around = now.clone();
                if above {
                    around = around.replace("## Rules", &format!("above{end}## Rules"));
                }
                around.push_str(&below);
                let mut expected: Vec<&str> = lines_of(text);
                if above {
                    expected.push("above");
                }
                expected.extend(lines_of(&below));
                let changed = rules().put(path, &around, Some(&left), "be brief");
                let Ok((changed, kept)) = changed else {
                    wrong.push(format!("change {changed:?}: {around:?}"));
                    continue;
                };
                if changed != around.replace("be kind", "be brief") {
                    wrong.push(format!("moved: {around:?} -> {changed:?}"));
                }
                match rules().take(path, &changed, &kept) {
                    Ok(back) if lines_of(&back) == expected => {}
                    back => wrong.push(format!("{around:?} -> {back:?}")),
                }
            }
        }
    }
    all_of(&wrong);
}

#[test]
fn a_file_whose_line_ends_change_after_the_section_is_put_still_knows_it() {
    let path = Path::new(FILE);
    for text in ["# T\nbody\n", "## Rules\n\n## Mine\nmine\n", ""] {
        let (now, left) = put(&rules(), FILE, text, "a\nb");
        let windows = now.replace('\n', "\r\n");
        let (same, _) = again(&rules(), FILE, &windows, &left, "a\nb");
        assert_eq!(same, windows);
        let back = rules().take(path, &windows, &left);
        assert_eq!(back, Ok(text.replace('\n', "\r\n")), "{windows:?}");
    }
}

fn orders(all: &[usize]) -> Vec<Vec<usize>> {
    if all.len() < 2 {
        return vec![all.to_vec()];
    }
    let mut out = Vec::new();
    for (nth, one) in all.iter().enumerate() {
        let mut rest = all.to_vec();
        rest.remove(nth);
        for mut order in orders(&rest) {
            order.insert(0, *one);
            out.push(order);
        }
    }
    out
}

fn three_in_and_out(start: &str) -> Vec<(bool, Vec<usize>, Vec<usize>, String)> {
    const NAMES: [&str; 3] = ["One", "Two", "Three"];
    let path = Path::new(FILE);
    let mut out = Vec::new();
    for first in orders(&[0, 1, 2]) {
        for second in orders(&[0, 1, 2]) {
            let mut text = start.to_owned();
            let mut lefts = Vec::new();
            for nth in &first {
                let one = piece(Kind::Section, NAMES[*nth]);
                let (now, left) = put(&one, FILE, &text, &format!("words {nth}"));
                text = now;
                lefts.push((*nth, left));
            }
            let mut every = true;
            for nth in &second {
                let one = piece(Kind::Section, NAMES[*nth]);
                let left = &lefts.iter().find(|one| one.0 == *nth).unwrap().1;
                match one.take(path, &text, left) {
                    Ok(back) => text = back,
                    Err(_) => every = false,
                }
            }
            out.push((every, first.clone(), second, text));
        }
    }
    out
}

const SHARED: &[&str] = &[
    "",
    "# T\nbody\n",
    "# T\nbody",
    "\u{feff}# T\r\nbody\r\n",
    "## One\n## Two\n## Three\n",
    "## One\n\n## Mine\n\nmine\n",
];

#[test]
fn several_sections_of_tisty_go_in_and_out_in_any_order_and_leave_the_lines_of_the_person() {
    let mut wrong = Vec::new();
    for start in SHARED {
        for (every, first, second, text) in three_in_and_out(start) {
            let undone = first.iter().rev().eq(second.iter());
            if !every || lines_of(&text) != lines_of(start) || undone && text != *start {
                wrong.push(format!("{start:?} {first:?} {second:?} -> {text:?}"));
            }
        }
    }
    all_of(&wrong);
}

#[test]
fn several_sections_of_tisty_taken_in_any_order_leave_at_most_a_last_line_end() {
    let mut wrong = Vec::new();
    for start in SHARED {
        for (_, first, second, text) in three_in_and_out(start) {
            let ended = !start.trim_start_matches('\u{feff}').is_empty()
                && !start.ends_with('\n')
                && text.trim_end_matches(['\r', '\n']) == *start;
            if text != *start && !ended {
                wrong.push(format!("{start:?} {first:?} {second:?} -> {text:?}"));
            }
        }
    }
    let many = wrong.len();
    wrong.truncate(6);
    assert!(wrong.is_empty(), "{many} wrong:\n{}", wrong.join("\n"));
}

#[test]
fn a_heading_inside_plus_front_matter_is_not_the_section() {
    for text in [
        "+++\n# Rules\ntitle = 1\n+++\n\nbody\n",
        "+++\n## Rules\n+++\n",
    ] {
        let got = tried(&rules(), text, "be kind").map(|one| one.0);
        assert_eq!(got, Ok(format!("{text}\n## Rules\n\nbe kind\n")));
    }
}

#[test]
fn words_that_leave_details_open_are_refused() {
    for open in ["<details>", "<details>\n<summary>s</summary>\n\nx"] {
        let got = tried(&rules(), "# T\n", open).map(|one| one.0);
        assert_eq!(got, Err(Refused::Unfit(Unfit::Words)), "{open:?}");
    }
}

#[test]
fn a_heading_that_would_open_a_comment_is_refused() {
    let got = piece(Kind::Section, "a <!--").fits(Path::new(FILE));
    assert_eq!(got, Err(Unfit::At));
}

#[test]
fn a_heading_of_tisty_goes_when_a_line_of_the_person_ends_in_another_way() {
    for (was, theirs) in [("# T\n", "new\r\n"), ("# T\r\n", "new\n")] {
        let (now, left) = put(&rules(), FILE, was, "be kind\nand brief");
        let around = format!("{theirs}{now}");
        assert_eq!(
            take(&rules(), FILE, &around, &left),
            format!("{theirs}{was}")
        );
    }
}

#[test]
fn what_others_write_under_the_words_of_tisty_stays_there_when_they_change_and_go() {
    for under in [
        "@notes.md\n",
        "\nand mine\n",
        "\n### Mine\n\nkeep\n",
        "```\ncode\n```\n",
    ] {
        let (now, left) = put(&rules(), FILE, "# T\n", "be kind\nand brief");
        let around = format!("{now}{under}");
        let (changed, kept) = again(&rules(), FILE, &around, &left, "be brief");
        assert_eq!(changed, format!("# T\n\n## Rules\n\nbe brief\n{under}"));
        let (same, _) = again(&rules(), FILE, &changed, &kept, "be brief");
        assert_eq!(same, changed);
        let back = take(&rules(), FILE, &changed, &kept);
        assert_eq!(back, format!("# T\n\n## Rules\n\n{under}"));
    }
}

#[test]
fn a_line_that_goes_on_where_the_words_of_tisty_ended_is_an_edit() {
    let (now, left) = put(&rules(), FILE, "", "be kind");
    let edited = now.replace("be kind", "be kinder");
    let got = rules().take(Path::new(FILE), &edited, &left);
    assert_eq!(got, Err(Refused::Edited));
}

#[test]
fn one_heading_is_one_name_however_its_marks_are_written() {
    let name = |at: &str| piece(Kind::Section, at).name();
    assert_eq!(name("## Rules"), name("##   Rules ##"));
    assert_ne!(name("## Rules"), name("### Rules"));
}
