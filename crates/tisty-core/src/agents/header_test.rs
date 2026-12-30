use super::*;
use crate::agents::{Event, GLOBAL, Tools, hook_doc};

const CARD: &str = "---\nagent: claude/skill/pr/SKILL.md\n---\n";

fn skill(words: &str) -> String {
    format!("{CARD}{words}")
}

fn headed(words: &str, name: Option<&str>, about: Option<&str>) -> Option<String> {
    let now = with_skill_header(&skill(words), name, about)?;
    now.strip_prefix(CARD).map(str::to_owned)
}

#[test]
fn only_the_side_that_is_told_changes_and_every_other_line_stays() {
    let words = "---\n# mine\nname: pr\nlicense: MIT\ndescription: >\n  Opens PRs\n  and more\n\ntools:\n- one\n---\nDo it.\n";
    assert_eq!(
        headed(words, Some("review"), None).unwrap(),
        words.replace("name: pr", "name: review")
    );
    assert_eq!(
        headed(words, None, Some("Checks: a PR's #1")).unwrap(),
        words.replace(
            "description: >\n  Opens PRs\n  and more\n",
            "description: 'Checks: a PR''s #1'\n"
        )
    );
}

#[test]
fn a_side_told_as_it_was_leaves_its_lines_as_they_were_written() {
    for about in [
        "description: >-\n  Opens PRs\n  and more",
        "description: |\n  Opens PRs\n  and more",
        "description: \"Opens PRs and more\"",
        "description: 'Opens PRs and more'",
        "description: Opens PRs\n  and more",
    ] {
        let words = format!("---\nname: pr\n{about}\n---\nDo it.\n");
        let now = headed(&words, Some("pr"), Some("Opens PRs and more"));
        assert_eq!(now.unwrap(), words);
    }
}

#[test]
fn a_header_that_cannot_be_read_is_mended_where_it_stands() {
    for (was, now) in [
        (
            "name: pr\ndescription: a: b",
            "name: pr\ndescription: 'a: b'",
        ),
        (
            "name: pr\nName: other\ndescription: a: b",
            "name: pr\ndescription: 'a: b'",
        ),
        (
            "\"name\": pr\ndescription:\n- one\n- two\nlicense: MIT",
            "\"name\": pr\ndescription: 'a: b'\nlicense: MIT",
        ),
        (
            "description: 'never closed",
            "name: pr\ndescription: 'a: b'",
        ),
        (
            "license: MIT",
            "name: pr\ndescription: 'a: b'\nlicense: MIT",
        ),
    ] {
        assert_eq!(
            headed(
                &format!("---\n{was}\n---\nDo it.\n"),
                Some("pr"),
                Some("a: b")
            )
            .unwrap(),
            format!("---\n{now}\n---\nDo it.\n"),
            "{was}"
        );
    }
}

#[test]
fn words_with_no_header_that_closes_get_one_above_them() {
    for words in [
        "Do it.\n",
        "",
        "---\nname: old\nDo it.\n",
        "\n---\nname: old\n---\n",
    ] {
        assert_eq!(
            headed(words, Some("pr"), Some("Opens PRs")).unwrap(),
            format!("---\nname: pr\ndescription: Opens PRs\n---\n{words}")
        );
    }
}

#[test]
fn a_header_is_never_left_without_one_of_the_two() {
    for words in [
        "Do it.\n",
        "---\nname: pr\n---\nDo it.\n",
        "---\nname: pr\ndescription:\n---\nDo it.\n",
        "---\nname: pr\ndescription: >\n---\nDo it.\n",
        "---\nname: pr\ndescription: Use when: forms\n---\nDo it.\n",
        "---\nname: pr\ndescription: one\ndescription: two\n---\nDo it.\n",
    ] {
        assert_eq!(headed(words, Some("review"), None), None, "{words}");
    }
    assert_eq!(with_skill_header("Do it.\n", Some("pr"), Some("a")), None);
}

#[test]
fn a_header_keeps_its_line_endings_its_mark_and_its_dots() {
    let words = "\u{feff}---\r\nname: pr\r\ndescription: Opens PRs\r\n...\r\nDo it.\r\n";
    assert_eq!(
        headed(words, Some("review"), None).unwrap(),
        words.replace("name: pr", "name: review")
    );
    assert_eq!(
        headed("Do it.\r\n", Some("pr"), Some("Opens PRs")).unwrap(),
        "---\r\nname: pr\r\ndescription: Opens PRs\r\n---\r\nDo it.\r\n"
    );
}

#[test]
fn a_hook_runs_at_another_moment_with_the_same_script() {
    let was = Trigger {
        event: Event::BeforeTool,
        tools: Tools::Shell,
        timeout: 10,
        agents: vec!["claude-code".to_owned()],
    };
    let now = Trigger {
        event: Event::Stop,
        tools: Tools::Any,
        timeout: 30,
        agents: vec!["claude-code".to_owned(), "codex".to_owned()],
    };
    let body = hook_doc("guard.sh", None, &was, "hook-event: start\n").unwrap();
    assert_eq!(Card::of(&body).unwrap().level, GLOBAL);
    let changed = with_trigger(&body, &now).unwrap();
    assert_eq!(changed, body.replace(&was.lines(), &now.lines()));

    let unfit = Trigger { timeout: 0, ..now };
    assert_eq!(with_trigger(&body, &unfit), None);
}

#[test]
fn the_header_of_a_skill_ends_where_it_closes() {
    let head = "---\nname: pr\n---\n";
    assert_eq!(skill_head(&format!("{head}Do it.\n---\n")), head);
    for none in ["", "Do it.\n", "---\nname: pr\n"] {
        assert_eq!(skill_head(none), "");
    }
}

#[test]
fn a_new_name_is_told_only_when_every_reader_reads_the_same() {
    let was = skill("---\nname: pr\ndescription: >\n  Opens PRs\n---\nDo it.\n");
    let to = |line: &str| renamed(&was, &was.replace("name: pr", line));

    for same in [
        was.clone(),
        was.replace("Do it", "Do that"),
        was.replace("Opens", "Closes"),
        was.replace("name: pr\n", ""),
        was.replace("name: pr", "name: pr\nallowed-tools: Bash(git *)"),
        was.replace('\n', "\r\n"),
    ] {
        assert_eq!(renamed(&was, &same), Renamed::No, "{same}");
    }
    for line in [
        "name: review",
        "Name: 'review'",
        "name: >\n  review",
        "\nname: review",
    ] {
        assert_eq!(to(line), Renamed::To("review".to_owned()), "{line}");
    }
    for line in [
        "name:",
        "name: &a review",
        "name: review # pr",
        "name: pr\nname: review",
        "name: pr\n\"na\\u006de\": review",
        "name: pr\n? name\n: review",
        "name: pr\n<<: *a",
        "name: pr\n{name: review}",
        "name: pr\n...",
        "name: pr\nmodel: x\u{2028}name: review",
        "name: pr\nmodel: x\u{85}name: review",
        "name: pr\nmodel: x\rname: review",
        "name: review\u{a0}",
        "name: 1e-5",
        "name: 0x1f",
        "name: 2026",
    ] {
        assert_eq!(to(line), Renamed::Unsure, "{line}");
    }
    assert_eq!(to("name: 3d-tools"), Renamed::To("3d-tools".to_owned()));
    let named = |name: &str| skill(&format!("---\nname: {name}\n---\nDo it.\n"));
    assert_eq!(
        renamed(&named("café"), &named("review\u{a0}")),
        Renamed::Unsure
    );
    let odd = skill("---\r\n\"name\": pr\r\nallowed-tools: [\r\n  Read\r\n]\r\n---\r\nDo it.\r\n");
    let mended = odd.replace("\r\n", "\n").replace("Do it", "Do that");
    assert_eq!(renamed(&odd, &mended), Renamed::No);
    for whole in [
        "---\n name: review\n description: x\n---\nDo it.\n",
        "---\n# mine\n name: review\n---\nDo it.\n",
        "---\nname: review\n\nDo it.\n",
    ] {
        assert_eq!(renamed(&was, &skill(whole)), Renamed::Unsure, "{whole}");
    }
    let bare = skill("Do it.\n");
    for above in ["", "\n", "\u{feff}", " \n"] {
        let will = skill(&format!("{above}---\nname: review\n---\nDo it.\n"));
        assert_eq!(renamed(&bare, &will), Renamed::To("review".to_owned()));
    }
}
