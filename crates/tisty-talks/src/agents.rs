/// One Tisty knows by the name it gives itself when it answers, whoever added it and however it is started. Any other is
/// talked with just the same, but nobody can tell whether it asks first, so only the person sends to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Familiar {
    pub named: &'static str,
    /// The client it is in Tisty's own list of them, by which its conversations are gone on with elsewhere.
    pub client: &'static str,
    pub asks: Asks,
}

/// The modes in which it asks first. The first is the one Tisty puts it in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asks {
    pub option: &'static str,
    pub modes: &'static [&'static str],
}

/// Only what was seen to ask. No standard name of a mode says it, for each agent gives its own.
pub static FAMILIAR: [Familiar; 1] = [Familiar {
    named: "@agentclientprotocol/claude-agent-acp",
    client: "claude-code",
    asks: Asks {
        option: "mode",
        modes: &["default", "plan"],
    },
}];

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
