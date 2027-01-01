use std::path::{Path, PathBuf};

use tisty_core::api::mcp::local_git::{is_worktree, origin, root_of};
use tisty_core::api::mcp::session_id::SessionId;

use super::said::{Client, Heard, Hosted};
use super::unrecorded::branch_of;

/// The session a hook speaks for, as its own agent names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtWork {
    pub client: &'static str,
    pub id: SessionId,
    pub parent: Option<SessionId>,
    pub subagent: bool,
}

impl AtWork {
    /// `linked` is the parent this session was tied to at its start: later calls may not name it.
    pub fn of(client: Client, heard: &Heard, linked: Option<&str>) -> Option<Self> {
        let named = client.hand(heard);
        let id = SessionId::read(named, heard.session())?;
        let parent = linked
            .into_iter()
            .chain([heard.parent(), heard.root_conversation()])
            .filter_map(|one| SessionId::read(named, one))
            .find(|one| *one != id);
        let subagent = parent.is_some() || inside_a_subagent(client, heard);
        Some(Self {
            client: named,
            id,
            parent,
            subagent,
        })
    }

    /// The one a person can take up again: a subagent's own ends with it.
    pub fn resumable(&self) -> &SessionId {
        self.parent.as_ref().unwrap_or(&self.id)
    }
}

// These name a subagent beside the session that started it, whose id the call still carries.
fn inside_a_subagent(client: Client, heard: &Heard) -> bool {
    match client {
        Client::ClaudeCode | Client::Codex | Client::Qwen => !heard.subagent().is_empty(),
        Client::Copilot => heard.nested(),
        Client::Cursor
        | Client::GeminiCli
        | Client::Antigravity
        | Client::Factory
        | Client::OpenCode
        | Client::Devin => false,
    }
}

/// Where the work is, with no folder in it: a path carries the person's name and lives on one computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkout {
    pub repo: Option<String>,
    pub branch: Option<String>,
}

/// Runs git once, so it is asked only when there is something to write.
pub fn checkout(heard: &Heard) -> Option<Checkout> {
    let root = root(heard)?;
    Some(Checkout {
        repo: origin::of(&root),
        branch: branch_of(&root),
    })
}

/// Read from two files and without git, so every write can ask it.
pub fn in_a_worktree(heard: &Heard) -> bool {
    root(heard).is_some_and(|root| is_worktree(&root))
}

fn root(heard: &Heard) -> Option<PathBuf> {
    let folder = Path::new(heard.folder());
    // A worktree deleted inside its own repo would be read as the checkout above it.
    folder.is_dir().then(|| root_of(folder)).flatten()
}

#[cfg(test)]
#[path = "at_work_test.rs"]
mod tests;
