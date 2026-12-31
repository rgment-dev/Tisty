use serde_json::{Value, json};
use tisty_core::State;
use tisty_core::model::Task;

use super::super::super::looking::brief;
use crate::mcp::kept::naming_tasks::{how_it_ended, standing};
use crate::mcp::kept::telling::told;
use crate::mcp::tasks::chores;
use tisty_core::api::tasks::sourced::{alike, already};

// A search by how a source starts finds it in any case, where two pages are told apart by it.
pub(super) fn searched(source: &str) -> String {
    alike(source).to_lowercase()
}

pub(super) fn filed_from(state: &State, source: &str, today: jiff::civil::Date) -> Value {
    let filed = already(state, source);
    if let Some(id) = filed.filter(|id| state.is_erased(*id)) {
        return told(
            "Already proposed from that source, and erased since: the person let it go. A \
             new task from this source takes `again`, and only if they want it back."
                .into(),
            json!({ "found": { "id": id.to_string(), "erased": true } }),
        );
    }
    if let Some(task) = filed
        .and_then(|id| state.tasks.get(&id))
        .filter(|one| one.hidden)
    {
        return told(
            format!(
                "Already proposed from that source, and the person put it out of sight. {}",
                chores::out_of_sight_again(task)
            ),
            json!({ "found": { "hidden": true } }),
        );
    }
    if filed
        .and_then(|id| state.tasks.get(&id))
        .is_some_and(Task::is_dropped)
    {
        return told(
            format!(
                "{} A new task from this source takes `again`, and only if they want it \
                 back.",
                chores::LET_GO
            ),
            json!({ "found": { "let_go": true } }),
        );
    }
    let held = filed.and_then(|id| state.tasks.get(&id));
    told(
        match held {
            Some(task) if !task.is_open() => format!(
                "Already proposed from that source, and closed since ({}): {:?}. {}; a new \
                 task from this source takes `again`.",
                standing(task),
                task.title,
                how_it_ended(task)
            ),
            Some(task) => format!(
                "Already proposed from that source: {:?}.{}",
                task.title,
                chores::said_done_way_out(task)
            ),
            None => "Nothing here came from that source.".into(),
        },
        json!({ "found": held.map(|task| brief(task, state, today)) }),
    )
}
