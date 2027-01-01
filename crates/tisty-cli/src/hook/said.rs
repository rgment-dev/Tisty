use serde::Deserialize;
use serde_json::Value;
use tisty_core::api::syncing::agents::hook_client::CLAUDE_DIR;
pub use tisty_core::api::syncing::agents::hook_client::{Client, DEVIN_DIR};

const EDITING: [&str; 17] = [
    "Edit",
    "Write",
    "MultiEdit",
    "NotebookEdit",
    "Create",
    "ApplyPatch",
    "write_file",
    "replace",
    "create",
    "edit",
    "write",
    "apply_patch",
    "str_replace_editor",
    "write_to_file",
    "replace_file_content",
    "multi_replace_file_content",
    "edit_file",
];
const SERVER: &str = "tisty";
const CALLS_MCP: &str = "call_mcp_tool";

/// Only the fields a hook reads: what an edit wrote is skipped, never held.
#[derive(Debug, Default, Deserialize)]
pub struct Heard {
    #[serde(default)]
    session_id: Option<Value>,
    #[serde(default, rename = "sessionId")]
    session_id_camel: Option<Value>,
    #[serde(default)]
    conversation_id: Option<Value>,
    #[serde(default, rename = "conversationId")]
    conversation_id_camel: Option<Value>,
    #[serde(default)]
    tool_name: Option<Value>,
    #[serde(default, rename = "toolName")]
    tool_name_camel: Option<Value>,
    #[serde(default, rename = "toolCall")]
    tool_call: Option<ToolCall>,
    #[serde(default)]
    mcp_server_name: Option<Value>,
    #[serde(default)]
    source: Option<Value>,
    #[serde(default)]
    stop_hook_active: Option<Value>,
    #[serde(default)]
    agent_id: Option<Value>,
    #[serde(default, rename = "agentId")]
    agent_id_camel: Option<Value>,
    #[serde(default)]
    parent_agent_id: Option<Value>,
    #[serde(default, rename = "parentAgentId")]
    parent_agent_id_camel: Option<Value>,
    #[serde(default)]
    parent_session_id: Option<Value>,
    #[serde(default)]
    calling_session_id: Option<Value>,
    #[serde(default, rename = "rootConversationId")]
    root_conversation_id: Option<Value>,
    #[serde(default)]
    session_title: Option<Value>,
    #[serde(default)]
    cwd: Option<Value>,
    #[serde(default)]
    workspace_roots: Option<Value>,
    #[serde(default, rename = "workspacePaths")]
    workspace_paths: Option<Value>,
    #[serde(default)]
    cursor_version: Option<serde::de::IgnoredAny>,
    #[serde(default)]
    transcript_path: Option<serde::de::IgnoredAny>,
}

/// Antigravity names the tool inside the call it is about to make.
#[derive(Debug, Default, Deserialize)]
struct ToolCall {
    #[serde(default)]
    name: Option<Value>,
    #[serde(default)]
    args: Option<McpNamed>,
}

/// Only the server and tool an MCP call names: whatever else the call carries is skipped.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum McpNamed {
    Named {
        #[serde(default, rename = "ServerName")]
        server: Option<Value>,
        #[serde(default, rename = "ToolName")]
        tool: Option<Value>,
    },
    Other(serde::de::IgnoredAny),
}

impl Heard {
    pub fn read(raw: &[u8]) -> Self {
        serde_json::from_slice(raw).unwrap_or_default()
    }

    pub fn session(&self) -> &str {
        [
            &self.session_id,
            &self.session_id_camel,
            &self.conversation_id,
            &self.conversation_id_camel,
        ]
        .into_iter()
        .find_map(|one| one.as_ref()?.as_str())
        .unwrap_or_default()
    }

    pub fn tool(&self) -> Option<&str> {
        let called = self.tool_call.as_ref().map(|call| &call.name);
        [&self.tool_name, &self.tool_name_camel]
            .into_iter()
            .chain(called)
            .find_map(|one| one.as_ref()?.as_str())
    }

    pub fn source(&self) -> &str {
        self.source
            .as_ref()
            .and_then(Value::as_str)
            .unwrap_or("startup")
    }

    pub fn tisty_tool(&self) -> Option<&str> {
        let named = self.tool()?;
        if named == CALLS_MCP {
            return self.called_mcp();
        }
        if let Some(server) = self.mcp_server_name.as_ref().and_then(Value::as_str) {
            return ours(server).then_some(named);
        }
        let tool = if let Some(rest) = named.strip_prefix("mcp__") {
            let (server, tool) = rest.rsplit_once("__")?;
            ours(server).then_some(tool)?
        } else if let Some((server, tool)) = named.split_once("___") {
            ours(server).then_some(tool)?
        } else if let Some(rest) = named.strip_prefix("MCP:") {
            // Cursor names no server here, so only a scoped tool name of ours counts.
            (rest.contains('_') && crate::mcp::is_tool(rest)).then_some(rest)?
        } else if let Some(rest) = named.strip_prefix("tisty_") {
            crate::mcp::is_tool(rest).then_some(rest)?
        } else {
            named
                .strip_prefix("mcp_tisty_")
                .or_else(|| named.strip_prefix("tisty-"))?
        };
        (!tool.is_empty()).then_some(tool)
    }

    // Antigravity calls an MCP tool through one tool of its own, naming the server and tool inside.
    fn called_mcp(&self) -> Option<&str> {
        let McpNamed::Named { server, tool } = self.tool_call.as_ref()?.args.as_ref()? else {
            return None;
        };
        let tool = tool.as_ref()?.as_str()?;
        (ours(server.as_ref()?.as_str()?) && !tool.is_empty()).then_some(tool)
    }

    pub fn edits(&self) -> bool {
        self.tool().is_some_and(|named| EDITING.contains(&named))
    }

    pub fn again(&self) -> bool {
        self.stop_active() == Some(true)
    }

    pub fn stop_active(&self) -> Option<bool> {
        self.stop_hook_active.as_ref().and_then(Value::as_bool)
    }

    pub fn subagent(&self) -> &str {
        first_said(&[&self.agent_id, &self.agent_id_camel])
    }

    pub fn nested(&self) -> bool {
        !first_said(&[&self.parent_agent_id, &self.parent_agent_id_camel]).is_empty()
    }

    pub fn parent(&self) -> &str {
        first_said(&[&self.parent_session_id, &self.calling_session_id])
    }

    /// Antigravity names the conversation at the top, itself when it is that one.
    pub fn root_conversation(&self) -> &str {
        first_said(&[&self.root_conversation_id])
    }

    /// Only Claude Code says it, as a session starts, and only when the person named it.
    pub fn session_title(&self) -> &str {
        first_said(&[&self.session_title])
    }

    /// The folder it works in; of several workspaces open at once, none can be told apart.
    pub fn folder(&self) -> &str {
        let cwd = first_said(&[&self.cwd]);
        if !cwd.is_empty() {
            return cwd;
        }
        let open = [&self.workspace_roots, &self.workspace_paths]
            .into_iter()
            .find_map(|one| one.as_ref()?.as_array());
        match open.map(Vec::as_slice) {
            Some([one]) => one.as_str().unwrap_or_default().trim(),
            _ => "",
        }
    }

    pub fn in_cursor(&self) -> bool {
        self.cursor_version.is_some()
    }

    pub fn kept_a_transcript(&self) -> bool {
        self.transcript_path.is_some()
    }
}

fn ours(server: &str) -> bool {
    server.to_lowercase().contains(SERVER)
}

fn first_said<'a>(all: &[&'a Option<Value>]) -> &'a str {
    all.iter()
        .filter_map(|one| one.as_ref()?.as_str())
        .map(str::trim)
        .find(|one| !one.is_empty())
        .unwrap_or_default()
}

/// Who the hooks of a client answer, as what it sent in tells.
pub trait Hosted {
    fn hosted(self, heard: &Heard, set: impl Fn(&str) -> bool) -> Self;
    fn hand(self, heard: &Heard) -> &'static str;
}

impl Hosted for Client {
    fn hosted(self, heard: &Heard, set: impl Fn(&str) -> bool) -> Self {
        let in_devin = self == Client::ClaudeCode
            && set(DEVIN_DIR)
            && !set(CLAUDE_DIR)
            && !heard.kept_a_transcript();
        match in_devin {
            true => Client::Devin,
            false => self,
        }
    }

    // Cursor runs the hooks in `~/.claude/settings.json` too, and its own agent is the one writing.
    fn hand(self, heard: &Heard) -> &'static str {
        match heard.in_cursor() {
            true => Client::Cursor.id(),
            false => self.id(),
        }
    }
}

#[cfg(test)]
#[path = "said_test.rs"]
mod tests;
