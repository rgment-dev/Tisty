use tisty_core::State;
use tisty_core::model::{Task, TaskId};

use super::said_done::marked_as;
use crate::mcp::mistaken::not_a_task_id;
use crate::mcp::{Refused, gone, history};

/// An open task, not folded away, named by its id.
pub(in crate::mcp) fn reaching<'a>(
    state: &'a State,
    said: &str,
) -> Result<(TaskId, &'a Task), Refused> {
    let Ok(id) = said.parse::<TaskId>() else {
        return Err(Refused::Tool(not_a_task_id(state, said)));
    };
    let Some(task) = state.tasks.get(&id).filter(|one| !one.put_away()) else {
        return Err(gone(state, said));
    };
    if !task.is_open() {
        return Err(history(task));
    }
    Ok((id, task))
}

pub(in crate::mcp) fn still_in_sight(now: &Task) -> bool {
    now.is_open() && !now.put_away()
}

pub(in crate::mcp) fn already_said_done(task: &Task, doing: &str) -> Option<Refused> {
    task.resolved.as_ref().map(|said| {
        Refused::Tool(format!(
            "{:?} has already been said {}, so {doing} now would speak over a mark nobody has \
             looked at yet. If that mark is yours and the work is not finished after all, take \
             it back first with `task_resolve` (`outcome: \"withdraw\"`, `body`: why), then \
             write. Otherwise say what you learnt with `task_note` and leave the task to the \
             person.",
            task.title,
            marked_as(said)
        ))
    })
}
