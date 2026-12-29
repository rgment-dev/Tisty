use tisty_platform::Program;

use super::{known_agent, marked_agent};

fn program(name: &str, words: &[&str]) -> Program {
    Program {
        name: name.to_string(),
        words: words.iter().map(|one| (*one).to_string()).collect(),
    }
}

fn alone(name: &str, words: &[&str]) -> Option<&'static str> {
    known_agent(&[program(name, words)])
}

#[test]
fn an_agent_that_is_a_program_of_its_own_is_known_by_its_name() {
    assert_eq!(
        alone("claude.exe", &["C:\\Users\\x\\.local\\bin\\claude.exe"]),
        Some("claude")
    );
    assert_eq!(alone("codex", &[]), Some("codex"));
    assert_eq!(alone("Cursor-Agent.EXE", &[]), Some("cursor-agent"));
}

#[test]
fn an_agent_a_runner_starts_is_known_by_its_package() {
    assert_eq!(
        alone(
            "node",
            &[
                "node",
                "--no-warnings",
                "/usr/lib/node_modules/@google/gemini-cli/dist/index.js",
            ],
        ),
        Some("@google/gemini-cli")
    );
    assert_eq!(
        alone(
            "node.exe",
            &[
                "C:\\Program Files\\nodejs\\node.exe",
                "C:\\npm\\node_modules\\@anthropic-ai\\claude-code\\cli.js",
            ],
        ),
        Some("@anthropic-ai/claude-code")
    );
    assert_eq!(
        alone("python3.12", &["python3.12", "/usr/local/bin/goose"]),
        Some("goose")
    );
}

#[test]
fn a_process_that_renamed_itself_is_known_by_the_word_it_was_started_with() {
    assert_eq!(alone("MainThread", &["claude"]), Some("claude"));
    assert_eq!(
        alone("2.1.0", &["/opt/bin/opencode", "run"]),
        Some("opencode")
    );
}

#[test]
fn an_ordinary_shell_git_or_script_is_no_agent() {
    assert_eq!(alone("bash", &["bash", "-c", "claude --help"]), None);
    assert_eq!(alone("git", &["git", "commit", "-m", "amp"]), None);
    assert_eq!(alone("node", &["node", "/home/x/project/build.js"]), None);
    assert_eq!(alone("vim", &["vim", "/home/x/claude"]), None);
    assert_eq!(alone("nodemon", &["nodemon", "/x/gemini-cli/a.js"]), None);
    assert_eq!(known_agent(&[]), None);
}

#[test]
fn a_folder_that_only_shares_an_agents_name_is_no_agent() {
    assert_eq!(alone("node", &["node", "/home/x/amp/build.js"]), None);
    assert_eq!(alone("bun", &["bun", "/home/x/claude/server.mjs"]), None);
    assert_eq!(alone("zsh", &["/home/x/codex/zsh"]), None);
    assert_eq!(alone("node", &["node", "/x/gemini-cli/build.js"]), None);
}

#[test]
fn the_nearest_agent_among_whoever_called_is_the_one_told() {
    let chain = [
        program("sh", &["sh", "hook"]),
        program("git", &["git"]),
        program("codex", &[]),
        program("claude", &[]),
    ];

    assert_eq!(known_agent(&chain), Some("codex"));
}

#[test]
fn an_agent_is_known_by_the_mark_it_leaves_and_an_empty_one_is_none() {
    let with = |named: &'static str, said: &'static str| {
        marked_agent(move |asked| (asked == named).then(|| said.to_string()))
    };

    assert_eq!(with("GEMINI_CLI", "1"), Some("gemini"));
    assert_eq!(with("AI_AGENT", "somebody_1_agent"), Some("AI_AGENT"));
    assert_eq!(with("CLAUDECODE", " "), None);
    assert_eq!(with("CLAUDE_PROJECT_DIR", "/x"), None);
}
