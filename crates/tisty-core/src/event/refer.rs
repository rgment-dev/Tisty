use serde::{Deserialize, Serialize};

use super::DeviceId;
use super::op::null_clears;
use crate::model::{LogId, RefId, RefKind, Reference, StepId};

/// What one writing says of a reference: only what it names changes, so two computers that change
/// different things of it keep both. Said of one that is not there it does nothing, unless `new`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Refer {
    pub reference: RefId,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub new: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    /// Null puts it on the whole task.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "null_clears")]
    pub step: Option<Option<StepId>>,
    /// Text and never an enum: a kind a later version adds must not refuse the whole store.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Said with `new` and never after: the id comes from it, so another target is another reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "null_clears")]
    pub title: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "null_clears")]
    pub repo: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "null_clears")]
    pub branch: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "null_clears")]
    pub commit: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "null_clears")]
    pub agent: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "null_clears")]
    pub session: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "null_clears")]
    pub computer: Option<Option<DeviceId>>,
    /// The journal note, written right after in the same batch, that carries its link for an older
    /// build; more than one only when a reference two computers put is put back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<LogId>,
    /// `at`, `by` and `via` are said only when one is put back or carried to another task.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<jiff::Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<DeviceId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    /// Said with `gone`: the last time it had been put again, so a hand that put it unseen keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<jiff::Timestamp>,
}

impl Refer {
    /// Only says who worked on the task and from where, which moves nothing of it.
    pub fn signs(&self) -> bool {
        let kind = self.kind.as_deref().map(RefKind::read);
        matches!(kind, Some(RefKind::Session | RefKind::Worktree))
    }

    pub fn to(reference: RefId) -> Self {
        Self {
            reference,
            ..Self::default()
        }
    }

    pub fn off(reference: RefId) -> Self {
        Self {
            gone: true,
            ..Self::to(reference)
        }
    }

    /// The whole of one as it stands, hand and hour included.
    pub fn again(was: &Reference) -> Self {
        let was = was.clone();
        Self {
            reference: was.id,
            new: true,
            gone: false,
            step: Some(was.step),
            kind: Some(was.kind),
            target: was.target,
            title: Some(was.title),
            repo: Some(was.repo),
            branch: Some(was.branch),
            commit: Some(was.commit),
            agent: Some(was.agent),
            session: Some(was.session),
            computer: Some(was.computer),
            notes: was.notes,
            at: Some(was.at),
            by: Some(was.by),
            via: was.via,
            seen: None,
        }
    }
}
