use tisty_core::State;
use tisty_core::model::Task;

use crate::mcp::when;

pub(in crate::mcp) const SAID_DONE_WAY_OUT: &str = "add what is new to it with `task_note`; new work \
    gets a task of its own with a `source` of its own, since an `#anchor` or `again` on this one \
    still reads as this task";

pub(in crate::mcp) fn said_done_way_out(task: &Task) -> String {
    match (&task.resolved, task.is_open()) {
        (Some(word), true) => format!(
            " It was already said {} on {} and waits for the person: {SAID_DONE_WAY_OUT}.",
            marked_as(word),
            when(word.at)
        ),
        _ => String::new(),
    }
}

// Branch and commit are asked for only where the task, its mother or a part carries code records.
pub(in crate::mcp) fn proof_asked(state: &State, task: &Task) -> &'static str {
    let mother = task.part_of.and_then(|whole| state.tasks.get(&whole));
    let coded = std::iter::once(task)
        .chain(mother)
        .chain(state.parts_of(task.id))
        .flat_map(|one| one.records.iter())
        .any(|one| one.kind == tisty_core::model::RecordKind::Pr || one.branch.is_some());
    match coded {
        true => "with the branch, the commit and how you verified it",
        false => "saying how you checked it",
    }
}

pub(in crate::mcp) fn marked_as(said: &tisty_core::model::Resolved) -> &'static str {
    if said.drop { "not to be done" } else { "done" }
}
