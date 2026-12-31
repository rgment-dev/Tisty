use tisty_core::State;
use tisty_core::model::TaskId;

use super::mistaken::tasks_titled;

/// The task a write names by its title, as a call reads it: the one task so titled, while open.
pub(crate) fn open_task_titled(state: &State, said: &str) -> Option<TaskId> {
    only_one_called(state, said, false)
}

// A write on a title that an archived task shares could land on the wrong one, so it waits for the id.
pub(in crate::mcp) fn only_one_called(state: &State, said: &str, reading: bool) -> Option<TaskId> {
    match tasks_titled(state, said).as_slice() {
        [one] if reading || one.is_open() => Some(one.id),
        _ => None,
    }
}
