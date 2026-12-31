use tisty_core::api::tasks::references::{RefId, Refused as Kept};
use tisty_core::model::{RecordId, TaskId};

use super::Plan;
use crate::mcp::kept::layer_refs::{Refs, referred_names};
use crate::mcp::kept::naming_tasks::gone;
use crate::mcp::kept::refused::Refused;
use crate::mcp::tasks::reference_items::Place;

impl<'a> Plan<'a> {
    pub(super) fn refused(&self, id: TaskId, place: Place, said: &str, why: Kept) -> Refused {
        let task = self.state.tasks.get(&id);
        let named = |reference: RefId| {
            let all: Vec<RefId> = task
                .map(|one| one.referred.iter().map(|one| one.id).collect())
                .unwrap_or_default();
            referred_names(&all).remove(&reference).unwrap_or_default()
        };
        let recorded = |record: RecordId| task.map(|one| Refs::of(one).of_id(record));
        match why {
            Kept::NoTask | Kept::PutAway => gone(&self.state, &id.to_string()),
            Kept::Recorded(record) => place.refused(format!(
                "{said:?} is already {} of this task, a record: it stays one, and `task_note` \
                 (`record`) moves it on.",
                recorded(record).unwrap_or_default()
            )),
            Kept::Already(other) => place.refused(format!(
                "the task already refers to that, as {}: change that one, and take this one off \
                 with `remove_references`.",
                named(other)
            )),
            Kept::NoTarget => place.refused(format!(
                "{said:?} is no document or task here: `workspace_search` finds its ID."
            )),
            Kept::NotATarget => place.refused(format!(
                "{said:?} is not an address a reference keeps: a web address, or a document, a \
                 task or an attachment of Tisty. A folder or a file of this computer is never \
                 kept, since what is written here reaches every computer of the person."
            )),
            Kept::NotASession => place.refused(format!(
                "{said:?} is not a session id as its client writes them. `agent` says whose it is \
                 when it is not yours."
            )),
            Kept::NotARepo => place.refused(
                "`repo` reads as `host/owner/name`, as its web address names it, never a folder.",
            ),
            Kept::NotAnAgent => {
                place.refused("`agent` is a client's name, such as `claude-code` or `codex`.")
            }
            Kept::NotATitle => place.refused("`title` is one line of 300 characters at most."),
            other => place.refused(format!("{other}, and {said:?} was sent.")),
        }
    }
}
