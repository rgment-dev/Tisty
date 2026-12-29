use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use ulid::Ulid;

use super::{LogId, SessionId, StepId};
use crate::event::DeviceId;

pub type RefId = Ulid;

/// What a reference points at. Kept in the log as text, so a kind a later version adds is read as
/// `Other` here and stays as it was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RefKind {
    Pr,
    Issue,
    Discussion,
    Ticket,
    Commit,
    Branch,
    Worktree,
    Session,
    Run,
    Release,
    Design,
    Page,
    Web,
    Doc,
    Task,
    File,
    Other,
}

impl RefKind {
    pub const ALL: [Self; 17] = [
        Self::Pr,
        Self::Issue,
        Self::Discussion,
        Self::Ticket,
        Self::Commit,
        Self::Branch,
        Self::Worktree,
        Self::Session,
        Self::Run,
        Self::Release,
        Self::Design,
        Self::Page,
        Self::Web,
        Self::Doc,
        Self::Task,
        Self::File,
        Self::Other,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Pr => "pr",
            Self::Issue => "issue",
            Self::Discussion => "discussion",
            Self::Ticket => "ticket",
            Self::Commit => "commit",
            Self::Branch => "branch",
            Self::Worktree => "worktree",
            Self::Session => "session",
            Self::Run => "run",
            Self::Release => "release",
            Self::Design => "design",
            Self::Page => "page",
            Self::Web => "web",
            Self::Doc => "doc",
            Self::Task => "task",
            Self::File => "file",
            Self::Other => "other",
        }
    }

    pub fn read(said: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|one| one.name() == said)
            .unwrap_or(Self::Other)
    }
}

/// Something that helps to understand a task or one of its steps. It has no stage: it neither
/// begins a step nor holds a task open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reference {
    pub id: RefId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<StepId>,
    /// As written, for a version that knows it; `RefKind` is how this one reads it.
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// The machine the session or the worktree lives on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub computer: Option<DeviceId>,
    /// The journal notes that carry its link for a build that knows no references: one per computer that put it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<LogId>,
    pub at: Timestamp,
    pub by: DeviceId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    /// When it was last put while already here, as two computers apart do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub again: Option<Timestamp>,
}

impl Reference {
    pub fn kind(&self) -> RefKind {
        RefKind::read(&self.kind)
    }

    /// Its session's id, only when it reads as one: whatever else arrived is never handed on.
    pub fn session_id(&self) -> Option<SessionId> {
        SessionId::read(self.agent.as_deref()?, self.session.as_deref()?)
    }
}

#[cfg(test)]
#[path = "reference_test.rs"]
mod tests;
