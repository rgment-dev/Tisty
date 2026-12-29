use tisty_platform::Program;

const AGENTS: [&str; 26] = [
    "agy",
    "amp",
    "antigravity",
    "auggie",
    "claude",
    "codex",
    "copilot",
    "crush",
    "cursor",
    "cursor-agent",
    "devin",
    "droid",
    "dsh",
    "gemini",
    "goose",
    "junie",
    "kilo",
    "kimi",
    "kiro",
    "kiro-cli",
    "openclaw",
    "opencode",
    "qwen",
    "trae",
    "vibe",
    "windsurf",
];
const RUNNERS: [&str; 4] = ["node", "bun", "deno", "python"];
// An agent a runner starts is a file inside its package, whose own name may say nothing.
const PACKAGES: [&str; 9] = [
    "@anthropic-ai/claude-code",
    "@openai/codex",
    "@github/copilot",
    "@google/gemini-cli",
    "@qwen-code/qwen-code",
    "node_modules/opencode-ai",
    "@sourcegraph/amp",
    "@augmentcode/auggie",
    "@kilocode/cli",
];

/// What an agent leaves on all it starts, as its own guide or code says, so it is there when a shell in between is gone.
pub const MARKS: [(&str, &str); 16] = [
    ("CLAUDECODE", "claude"),
    ("CLINE_ACTIVE", "cline"),
    ("CODEX_CI", "codex"),
    ("CODEX_THREAD_ID", "codex"),
    ("COPILOT_AGENT_SESSION_ID", "copilot"),
    ("COPILOT_CLI", "copilot"),
    ("CURSOR_AGENT", "cursor"),
    ("CURSOR_VERSION", "cursor"),
    ("DEVIN_PROJECT_DIR", "devin"),
    ("FACTORY_PROJECT_DIR", "droid"),
    ("GEMINI_CLI", "gemini"),
    ("GEMINI_SESSION_ID", "gemini"),
    ("GOOSE_TERMINAL", "goose"),
    ("OPENCODE", "opencode"),
    ("QWEN_CODE", "qwen"),
    ("AI_AGENT", "AI_AGENT"),
];

/// The agent that left its mark on this process, as `var` reads its environment.
pub fn marked_agent(var: impl Fn(&str) -> Option<String>) -> Option<&'static str> {
    MARKS
        .into_iter()
        .find(|(named, _)| var(named).is_some_and(|said| !said.trim().is_empty()))
        .map(|(_, agent)| agent)
}

/// The first agent Tisty knows by name among whoever started this. One that hides its name passes unseen.
pub fn known_agent(started_by: &[Program]) -> Option<&'static str> {
    started_by.iter().find_map(|one| {
        // A program may rename itself while it runs, and the system then lists that name alone.
        let mut words = one.words.iter();
        let names = [Some(bare(&one.name)), words.next().map(|said| bare(said))];
        let runs_a_file = names.iter().flatten().any(|name| {
            let version = |rest: &str| rest.bytes().all(|b| b.is_ascii_digit() || b == b'.');
            RUNNERS
                .iter()
                .any(|runner| name.strip_prefix(runner).is_some_and(version))
        });
        let file = words.find(|word| !word.starts_with('-'));
        names
            .iter()
            .flatten()
            .find_map(|name| agent(name))
            .or_else(|| file.filter(|_| runs_a_file).and_then(|at| packaged(at)))
    })
}

fn agent(name: &str) -> Option<&'static str> {
    AGENTS.into_iter().find(|one| *one == name)
}

fn packaged(script: &str) -> Option<&'static str> {
    let script = script.replace('\\', "/").to_lowercase();
    let whole = format!("/{script}/");
    PACKAGES
        .into_iter()
        .find(|one| whole.contains(&format!("/{one}/")))
        .or_else(|| agent(&bare(&script)))
}

fn bare(name: &str) -> String {
    let name = name.replace('\\', "/").to_lowercase();
    let name = name.rsplit('/').next().unwrap_or_default();
    [".exe", ".js", ".mjs", ".cjs", ".py"]
        .iter()
        .find_map(|ending| name.strip_suffix(ending))
        .unwrap_or(name)
        .to_string()
}

#[cfg(test)]
#[path = "calling_test.rs"]
mod tests;
