//! The assistants a hook of the person's runs for, and how each is told what came of it, in its own shape.

use serde_json::json;

/// Set by Devin for the hooks of Claude Code it runs as its own.
pub const DEVIN_DIR: &str = "DEVIN_PROJECT_DIR";
pub const CLAUDE_DIR: &str = "CLAUDE_PROJECT_DIR";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Client {
    ClaudeCode,
    Cursor,
    GeminiCli,
    Copilot,
    Codex,
    Antigravity,
    Qwen,
    Factory,
    OpenCode,
    Devin,
}

impl Client {
    pub fn named(id: &str) -> Option<Self> {
        match id {
            "claude-code" => Some(Client::ClaudeCode),
            "cursor" => Some(Client::Cursor),
            "gemini-cli" => Some(Client::GeminiCli),
            "copilot" => Some(Client::Copilot),
            "codex" => Some(Client::Codex),
            "antigravity" => Some(Client::Antigravity),
            "qwen" => Some(Client::Qwen),
            "factory" => Some(Client::Factory),
            "opencode" => Some(Client::OpenCode),
            "devin" => Some(Client::Devin),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Client::ClaudeCode => "claude-code",
            Client::Cursor => "cursor",
            Client::GeminiCli => "gemini-cli",
            Client::Copilot => "copilot",
            Client::Codex => "codex",
            Client::Antigravity => "antigravity",
            Client::Qwen => "qwen",
            Client::Factory => "factory",
            Client::OpenCode => "opencode",
            Client::Devin => "devin",
        }
    }

    pub fn started(self, context: &str) -> String {
        match self {
            Client::ClaudeCode
            | Client::GeminiCli
            | Client::Codex
            | Client::Qwen
            | Client::Factory
            | Client::Devin => json!({
                "hookSpecificOutput": {
                    "hookEventName": "SessionStart",
                    "additionalContext": context,
                }
            }),
            Client::Cursor => json!({ "additional_context": context }),
            Client::Copilot => json!({ "additionalContext": context }),
            Client::Antigravity => json!({
                "injectSteps": [{ "systemMessage": { "systemMessage": context } }]
            }),
            Client::OpenCode => json!({ "context": context }),
        }
        .to_string()
    }

    pub fn denied(self, reason: &str) -> String {
        match self {
            Client::ClaudeCode | Client::Codex | Client::Qwen | Client::Factory => json!({
                "hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "permissionDecision": "deny",
                    "permissionDecisionReason": reason,
                }
            }),
            Client::Cursor => json!({ "permission": "deny", "agent_message": reason }),
            Client::GeminiCli | Client::Antigravity => {
                json!({ "decision": "deny", "reason": reason })
            }
            Client::Copilot => json!({
                "permissionDecision": "deny",
                "permissionDecisionReason": reason,
            }),
            Client::OpenCode => json!({ "deny": reason }),
            Client::Devin => json!({ "decision": "block", "reason": reason }),
        }
        .to_string()
    }

    pub fn let_through(self, context: &str) -> Option<String> {
        match self {
            Client::ClaudeCode => Some(
                json!({
                    "hookSpecificOutput": {
                        "hookEventName": "PreToolUse",
                        "additionalContext": context,
                    }
                })
                .to_string(),
            ),
            Client::Cursor
            | Client::GeminiCli
            | Client::Copilot
            | Client::Codex
            | Client::Antigravity
            | Client::Qwen
            | Client::Factory
            | Client::OpenCode
            | Client::Devin => None,
        }
    }

    pub fn after_shell(self, context: &str) -> Option<String> {
        match self {
            Client::ClaudeCode | Client::Devin => Some(
                json!({
                    "hookSpecificOutput": {
                        "hookEventName": "PostToolUse",
                        "additionalContext": context,
                    }
                })
                .to_string(),
            ),
            Client::OpenCode => Some(json!({ "context": context }).to_string()),
            Client::Cursor
            | Client::GeminiCli
            | Client::Copilot
            | Client::Codex
            | Client::Antigravity
            | Client::Qwen
            | Client::Factory => None,
        }
    }

    pub fn handed_back(self, reason: &str) -> String {
        match self {
            Client::Cursor => json!({ "followup_message": reason }),
            // Antigravity keeps the agent going on `continue`, with the reason as a system message.
            Client::Antigravity => json!({ "decision": "continue", "reason": reason }),
            Client::OpenCode => json!({ "followup": reason }),
            Client::ClaudeCode
            | Client::GeminiCli
            | Client::Copilot
            | Client::Codex
            | Client::Qwen
            | Client::Factory
            | Client::Devin => {
                json!({ "decision": "block", "reason": reason })
            }
        }
        .to_string()
    }
}
