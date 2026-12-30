/// How an agent is opened, and how Tisty tells that it asks before it acts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Way {
    /// The client it is in Tisty's own list of them.
    pub client: &'static str,
    pub program: &'static str,
    pub args: &'static [&'static str],
    /// What it calls itself when it answers. Another name is another program, of which nothing is known.
    pub named: &'static [&'static str],
    pub asks: Option<Asks>,
}

/// The modes in which it asks first. The first is the one Tisty puts it in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asks {
    pub option: &'static str,
    pub modes: &'static [&'static str],
}

/// Only what was seen to work, or what its own guide gives. With no `asks`, nobody but the person sends to it.
pub const WAYS: [Way; 4] = [
    Way {
        client: "claude-code",
        program: "claude-agent-acp",
        args: &[],
        named: &["@agentclientprotocol/claude-agent-acp"],
        asks: Some(Asks {
            option: "mode",
            modes: &["default", "plan"],
        }),
    },
    Way {
        client: "codex",
        program: "codex-acp",
        args: &[],
        named: &[],
        asks: None,
    },
    Way {
        client: "gemini-cli",
        program: "gemini",
        args: &["--acp"],
        named: &[],
        asks: None,
    },
    Way {
        client: "copilot",
        program: "copilot",
        args: &["--acp", "--stdio"],
        named: &[],
        asks: None,
    },
];

pub fn way(client: &str) -> Option<&'static Way> {
    WAYS.iter().find(|one| one.client == client)
}

/// What an agent leaves to those it starts, by which another would take itself for part of its session.
/// Only these go: where the person keeps their settings and their keys is theirs to say.
pub const OF_ANOTHER_SESSION: [&str; 8] = [
    "CLAUDECODE",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_HOST_SESSION_ID",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_SSE_PORT",
];
