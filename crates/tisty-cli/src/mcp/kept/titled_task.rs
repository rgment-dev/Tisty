use tisty_core::State;

use super::mistaken::tasks_titled;

/// The task a write names by its title, as a call reads it: the one task so titled, while open.
pub(crate) fn open_task_titled(state: &State, said: &str) -> Option<tisty_core::model::TaskId> {
    match tasks_titled(state, said).as_slice() {
        [one] if one.is_open() => Some(one.id),
        _ => None,
    }
}
