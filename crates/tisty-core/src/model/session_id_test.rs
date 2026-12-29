use super::*;

const UUID: &str = "3f2b8c1a-9d4e-4f6a-b1c2-0a9b8c7d6e5f";

fn refused(client: &str, said: &[&str]) {
    for one in said {
        assert_eq!(SessionId::read(client, one), None, "{client} {one:?}");
    }
}

#[test]
fn a_client_that_names_sessions_by_uuid_takes_only_the_canonical_form() {
    for client in [
        "claude-code",
        "codex",
        "gemini-cli",
        "copilot",
        "antigravity",
    ] {
        assert_eq!(
            SessionId::read(client, UUID).map(|one| one.as_str().to_string()),
            Some(UUID.to_string()),
            "{client}"
        );
        refused(
            client,
            &[
                &UUID[..35],
                &format!(" {UUID}"),
                &format!("{UUID} "),
                &format!("{UUID}\n"),
                &UUID.replace('-', ""),
                &format!("{{{UUID}}}"),
                &format!("{UUID}-0"),
                "abc123",
                "",
            ],
        );
    }
}

#[test]
fn any_other_client_takes_a_plain_word_of_up_to_128_characters() {
    let longest = "a".repeat(128);
    for fine in ["a", "7", "ses_01-AbC", longest.as_str(), UUID] {
        assert!(SessionId::read("cursor", fine).is_some(), "{fine}");
    }
    refused(
        "cursor",
        &["", "-a", "_a", "a b", "a.b", "é1", &"a".repeat(129)],
    );
}

#[test]
fn a_session_id_can_read_as_no_path_option_command_or_key() {
    let said = [
        "/home/someone/session",
        r"C:\Users\someone\session",
        "../up",
        "--resume",
        "-x",
        "a;rm",
        "$(whoami)",
        "a\nrm",
        "a|b",
        "a&b",
        "ghp_abcdefghijklmnopqrstuvwxyz0123456789",
        "sk-abcdefghijklmnopqrstuvwxyz0123456789",
    ];
    refused("cursor", &said);
    refused("claude-code", &said);
}
