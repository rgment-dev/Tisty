use tisty_core::State;
use tisty_core::model::{Task, TaskId};

use crate::mcp::kept::mistaken::not_a_task_id;
use crate::mcp::kept::naming_tasks::gone;
use crate::mcp::kept::refused::Refused;

// A task the person let go is no task to an agent, so the answer names nothing of it.
pub(in crate::mcp) const LET_GO: &str =
    "Already a task from that source, and closed since: the person let it go.";

pub(in crate::mcp) fn out_of_sight_again(task: &Task) -> &'static str {
    match task.is_open() {
        true => "It waits for them: leave it unless they bring it up.",
        false => "Only if they want it back, propose it once more with `again` set.",
    }
}

// A task the person put out of sight is no task to an agent; one they dropped is their decision alone, as `gone` tells.
pub(in crate::mcp) fn seen_task<'a>(
    state: &'a State,
    said: &str,
) -> Result<(TaskId, &'a Task), Refused> {
    let Ok(id) = said.parse::<TaskId>() else {
        return Err(Refused::Tool(not_a_task_id(state, said)));
    };
    match state.tasks.get(&id).filter(|one| !one.put_away()) {
        Some(task) => Ok((id, task)),
        None => Err(gone(state, said)),
    }
}
