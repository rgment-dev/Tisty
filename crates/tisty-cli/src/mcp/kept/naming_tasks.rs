use serde_json::Value;
use tisty_core::event::{Op, TaskPatch};
use tisty_core::model::{Task, TaskId};
use tisty_core::{Pen, State, Store};

use super::dropped_tasks;
use super::ended::named;
use super::hitching::hitch;
use super::refused::{Refused, moved};
use super::shown::when;
use super::unpathing::unpathed_body;
use super::within_reach::still_in_sight;

// The door turns a task's file away before any tool runs, so its page is named here by the task's id.
pub(in crate::mcp) fn task_named(state: &State, which: &str) -> Option<TaskId> {
    which
        .parse::<TaskId>()
        .ok()
        .filter(|id| state.tasks.get(id).is_some_and(|one| !one.hidden))
}

/// The tombstone knows: what the person erased is said to be erased, not merely missing.
pub(in crate::mcp) fn gone(state: &State, said: &str) -> Refused {
    match said.parse::<TaskId>() {
        Ok(id) if state.is_erased(id) => Refused::Tool(format!(
            "{said} was erased by the person, and stays erased. If the same work has come back, \
             propose it anew."
        )),
        Ok(id) if let Some(refused) = dropped_tasks::refused(state, id) => refused,
        _ => Refused::Tool(format!(
            "no task here has the id {said}. It may have been deleted."
        )),
    }
}

/// Writes on a task that still stands with the store held: one deleted meanwhile would swallow it in silence.
pub(in crate::mcp) fn landing(store: &mut Store, id: TaskId, ops: Vec<Op>) -> Result<(), Refused> {
    if store.write_on(ops, id).map_err(hitch)?.is_some() {
        return Ok(());
    }
    let now = State::replay(&store.read_all().map_err(hitch)?);
    Err(gone(&now, &id.to_string()))
}

/// Writes the priority, tags or reminders worked out from `read` only while the task still holds
/// the ones read: each goes in whole, so it would undo what somebody else set meanwhile.
pub(in crate::mcp) fn landing_as_read(
    store: &mut Store,
    read: &Task,
    patch: TaskPatch,
) -> Result<(), Refused> {
    let id = read.id;
    let (priority, tags, reminders) = (
        patch.priority.is_some(),
        patch.tags.is_some(),
        patch.reminders.is_some(),
    );
    let written = store
        .write_unless(vec![Op::TaskUpdate { id, d: patch }], |events| {
            State::replay(events).tasks.get(&id).is_none_or(|now| {
                !still_in_sight(now)
                    || (priority && now.priority != read.priority)
                    || (tags && now.tags != read.tags)
                    || (reminders && now.reminders != read.reminders)
            })
        })
        .map_err(hitch)?;
    if written.is_some() {
        return Ok(());
    }
    let now = State::replay(&store.read_all().map_err(hitch)?);
    Err(match now.tasks.contains_key(&id) {
        true => moved(read),
        false => gone(&now, &id.to_string()),
    })
}

pub(in crate::mcp) fn standing(task: &Task) -> String {
    match task.completed_at.filter(|_| !task.is_open()) {
        Some(at) => format!("{} {}", named(task.status), when(at)),
        None => named(task.status).to_string(),
    }
}

/// Done and dropped are not the same thing to tell the person who asks; and what they hid,
/// `read` does not reach.
pub(in crate::mcp) fn how_it_ended(task: &Task) -> String {
    let mut said = match task.status {
        tisty_core::model::Status::Dropped if task.dropped_by_agent() => {
            "An agent dropped it — the person never decided it — and it is history".to_string()
        }
        tisty_core::model::Status::Dropped => {
            "The person dropped it — they decided not to do it — and it is history".to_string()
        }
        _ => "It is done, and history".to_string(),
    };
    if task.hidden {
        said.push_str(", put away by the person where `workspace_read` does not reach");
    }
    match &task.reopen_asked {
        Some(asked) => said.push_str(&format!(
            "; asked {} to reopen, which waits for the person",
            when(asked.at)
        )),
        None if task.left_closed => said.push_str("; asked to reopen, the person left it closed"),
        None => {}
    }
    said
}

/// Where an agent meets a closed task's wall is where it learns it may ask for it back.
pub(crate) fn ask_to_reopen(task: &tisty_core::model::Task) -> &'static str {
    let askable = task.status == tisty_core::model::Status::Done
        && !task.hidden
        && task.reopen_asked.is_none()
        && !task.left_closed;
    match askable {
        true => {
            " If it closed too soon or what it delivered failed, ask to reopen it with \
             `task_resolve` (`outcome: \"reopen\"`)."
        }
        false => "",
    }
}

/// Attaching records where a file came from, and those paths are the person's disk. The agent
/// needs the card, not the shape of their home directory.
pub(in crate::mcp) fn kept_here(body: &str) -> String {
    unpathed_body(body)
}

// Paths go before the lines are joined: joined first, a fence that opens the text would take in all of it.
pub(in crate::mcp) fn kept_on_one_line(body: &str) -> String {
    tisty_core::text::one_line(&kept_here(body))
}

pub(in crate::mcp) const UNPATHED: &str = "A path on this machine reads as [path] here, unless it was written in backticks; the person \
     sees it whole in the window.";

pub(in crate::mcp) fn list_of<'a>(state: &'a State, task: &Task) -> Option<&'a str> {
    task.list
        .and_then(|at| state.lists.get(&at))
        .map(|one| one.name.as_str())
}

pub(in crate::mcp) fn placed(state: &State, task: &Task) -> String {
    list_of(state, task).map_or_else(|| "in the inbox".to_string(), |one| format!("in {one}"))
}

// A client that hands the model only the text must still see when a task is due, as `fields` kept it.
pub(in crate::mcp) fn facts_line(whole: &Value) -> String {
    let word = |key: &str| whole.get(key).and_then(Value::as_str);
    let listed = |key: &str| -> Vec<String> {
        whole
            .get(key)
            .and_then(Value::as_array)
            .map(|all| {
                all.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut said: Vec<String> = Vec::new();
    let mut put = |key: &str, shown: &dyn Fn(&str) -> String| {
        if let Some(one) = word(key) {
            said.push(shown(one));
        }
    };
    put("date", &|on| format!("date {on}"));
    put("deadline", &|owed| format!("deadline {owed}"));
    put("standing", &|how| how.replace('_', " "));
    put("priority", &|rank| format!("priority {rank}"));
    put("for", &|whose| format!("for the {whose}"));
    put("said_done", &|at| format!("said done {at}"));
    put("said_not_doing", &|at| format!("said not doing {at}"));
    put("reopen_asked", &|at| format!("asked to reopen {at}"));
    put("part_of", &|whole| format!("part of {whole}"));
    put("parts", &|parts| format!("parts {parts} closed"));
    put("source", &|from| format!("source {from}"));
    let reminders = listed("reminders");
    if !reminders.is_empty() {
        said.push(format!("reminders {}", reminders.join(", ")));
    }
    let tags: Vec<String> = listed("tags")
        .iter()
        .map(|one| format!("#{}", one.trim_start_matches('#')))
        .collect();
    if !tags.is_empty() {
        said.push(format!("tags {}", tags.join(" ")));
    }
    match said.is_empty() {
        true => String::new(),
        false => format!("\n{}", said.join(" · ")),
    }
}

pub(in crate::mcp) fn named_task(state: &State, task: &Task) -> String {
    format!("{:?} {} [{}]", task.title, placed(state, task), task.id)
}

#[cfg(test)]
#[path = "naming_tasks_test.rs"]
mod tests;
