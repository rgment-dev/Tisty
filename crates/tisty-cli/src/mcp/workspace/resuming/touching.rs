use std::collections::BTreeMap;

use tisty_core::event::Event;
use tisty_core::model::TaskId;
use tisty_core::{Op, State};
use ulid::Ulid;

pub(super) fn touched_task(
    state: &State,
    owners: &BTreeMap<String, TaskId>,
    named: &str,
    id: &str,
) -> Option<TaskId> {
    if named.starts_with("task.") {
        return id.parse().ok();
    }
    if !named.starts_with("doc.") {
        return None;
    }
    // Writing a task's document is that task moving, never a document of its own.
    let kept = state.docs.get(&id.parse::<Ulid>().ok()?)?;
    owners.get(&kept.file).copied()
}

// The note that carries a reference's link for an older Tisty is that reference, told already.
pub(super) fn backs_a_reference(state: &State, event: &Event) -> bool {
    let (id, entry) = match &event.op {
        Op::TaskLog { id, d } => (id, d.entry),
        Op::TaskLogEdit { id, d } => (id, d.entry),
        _ => return false,
    };
    state
        .tasks
        .get(id)
        .and_then(|task| task.entry(entry))
        .is_some_and(|one| one.backing)
}

pub(super) fn what_it_touched(event: &Event) -> Option<(String, String)> {
    if matches!(&event.op, Op::TaskRef { d, .. } if d.signs()) {
        return None;
    }
    let said = serde_json::to_value(&event.op).ok()?;
    let named = said.get("op")?.as_str()?.to_string();
    let id = said.get("id")?.as_str()?.to_string();
    Some((named, id))
}
