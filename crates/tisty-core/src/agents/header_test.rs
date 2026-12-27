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
