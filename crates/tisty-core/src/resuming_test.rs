use super::*;

const ID: &str = "0f8e2c1a-1111-4222-8333-944455556666";
const KNOWN: [&str; 5] = [
    "claude-code",
    "codex",
    "gemini-cli",
    "copilot",
    "antigravity",
];

fn told(client: &str) -> Resume {
    resume(client, ID).unwrap()
}

#[test]
fn each_agent_is_resumed_as_its_own_guide_says() {
    let said = [
        ("claude-code", "claude", "--resume", "claude --resume "),
        ("codex", "codex", "resume", "codex resume "),
        ("gemini-cli", "gemini", "--resume", "gemini --resume "),
        (
            "antigravity",
            "agy",
            "--conversation",
            "agy --conversation ",
        ),
    ];
    for (client, program, flag, line) in said {
        let way = told(client);
        assert_eq!(way.program, program, "{client}");
        assert_eq!(way.args, [flag, ID], "{client}");
        assert_eq!(way.line(), [line, ID].concat(), "{client}");
    }
}

#[test]
fn copilot_is_given_the_id_joined_to_its_flag_so_it_cannot_stand_alone() {
    let way = told("copilot");
    assert_eq!(way.program, "copilot");
    assert_eq!(way.args, [format!("--resume={ID}")]);
    assert_eq!(
        way.line(),
        "copilot --resume=0f8e2c1a-1111-4222-8333-944455556666"
    );
}

#[test]
fn only_gemini_and_antigravity_must_be_resumed_from_their_folder() {
    let bound: Vec<&str> = KNOWN
        .into_iter()
        .filter(|one| told(one).in_its_folder)
        .collect();
    assert_eq!(bound, ["gemini-cli", "antigravity"]);
}

#[test]
fn an_agent_is_known_by_whatever_name_it_gives_itself() {
    for (alias, id) in [
        ("codex-mcp-client", "codex"),
        ("Codex CLI", "codex"),
        ("Claude Code", "claude-code"),
        ("claude-code/1.2", "claude-code"),
        ("gemini", "gemini-cli"),
    ] {
        assert_eq!(resume(alias, ID), Some(told(id)), "{alias}");
    }
}

#[test]
fn an_agent_with_no_known_way_back_is_offered_none() {
    for client in [
        "cursor",
        "qwen",
        "factory",
        "opencode",
        "devin",
        "someone",
        "plugin:claude-code",
        "",
    ] {
        assert_eq!(resume(client, ID), None, "{client}");
    }
}

#[test]
fn an_id_that_is_not_the_agents_own_never_reaches_a_command() {
    for said in [
        "",
        "abc123",
        "--dangerously-skip-permissions",
        "-r",
        "0f8e2c1a-1111-4222-8333-944455556666 --yolo",
        "0f8e2c1a-1111-4222-8333-944455556666\nls",
        "0f8e2c1a-1111-4222-8333-944455556666;ls",
        "$(ls)",
        "../abc",
    ] {
        for client in KNOWN {
            assert_eq!(resume(client, said), None, "{client}: {said:?}");
        }
    }
}

#[test]
fn a_line_needs_no_quotes_and_splits_back_into_its_program_and_arguments() {
    for client in KNOWN {
        let way = told(client);
        let line = way.line();
        assert!(
            line.chars()
                .all(|one| one.is_ascii_alphanumeric() || "-= ".contains(one)),
            "{line}"
        );
        let words: Vec<&str> = line.split(' ').collect();
        assert_eq!(words[0], way.program);
        assert_eq!(words[1..], way.args);
    }
}
