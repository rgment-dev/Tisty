use crate::event::Event;
use crate::model::Task;
use crate::state::{Fill, State};

impl State {
    pub fn replay(events: &[Event]) -> Self {
        // Counting a task reads all it holds, so over a history it is counted once, at the end.
        let mut state = Self {
            fill: Fill::Summary,
            ..Self::default()
        };
        for event in events {
            state.apply(event);
        }
        state.fill = Fill::Whole;
        state.tasks.values_mut().for_each(Task::retally);
        state
    }
}

#[cfg(test)]
#[path = "replaying_test.rs"]
mod tests;
