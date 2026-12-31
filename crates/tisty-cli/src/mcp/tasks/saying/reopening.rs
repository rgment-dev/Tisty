use serde_json::{Value, json};
use tisty_core::Pen;
use tisty_core::event::{LogAdd, Op, Resolve};
use tisty_core::{Paths, State};
use ulid::Ulid;

use crate::mcp::kept::asked::text;
use crate::mcp::kept::doc_names;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::refused::{Refused, moved};
use crate::mcp::kept::shown::when;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::told;
use crate::mcp::tasks::chores;
use crate::mcp::tasks::chores::seen_task;

/// Asking to reopen is a word as saying done is: the task stays closed until the person answers.
pub(in crate::mcp) fn say_reopen(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let Some(said) = text(args, "task") else {
        return Err(Refused::Tool(
            "asking to reopen a task needs the `task` id.".into(),
        ));
    };
    let Some(body) = text(args, "body") else {
        return Err(Refused::Tool(
            "asking to reopen a task needs a `body`: what of its aim was not met, and the proof. \
             Without it the person has only your word."
                .into(),
        ));
    };
    let (state, mut store) = opened(paths)?;
    let (id, task) = seen_task(&state, &said)?;
    if let Some(refusal) = not_to_reopen(&state, task) {
        return Err(refusal);
    }

    let zone = jiff::tz::TimeZone::system();
    let entry = Ulid::generate();
    let written = store
        .write_unless(
            vec![
                Op::TaskLog {
                    id,
                    d: LogAdd::new(entry, body).in_zone(zone.iana_name().map(str::to_string)),
                },
                Op::TaskReopenAsk {
                    id,
                    d: Resolve::new(entry).said_by(jiff::Timestamp::now(), store.device().clone()),
                },
            ],
            |events| {
                let held = State::replay(events);
                held.tasks.get(&id).is_none_or(|now| {
                    now.status != tisty_core::model::Status::Done
                        || now.folded()
                        || now.reopen_asked.is_some()
                        || now.left_closed
                })
            },
        )
        .map_err(hitch)?;
    if written.is_none() {
        return Err(moved(task));
    }
    Ok(told(
        format!(
            "Asked the person to reopen {:?}. It stays closed until they decide; `workspace_read` \
             tells you when they have.",
            task.title
        ),
        json!({
            "id": id.to_string(),
            "title": task.title,
            "link_for_the_person": doc_names::linked_task(&task.title, &id.to_string()),
            "open": false,
            "reopen_asked": true,
        }),
    ))
}

fn not_to_reopen(state: &State, task: &tisty_core::model::Task) -> Option<Refused> {
    let title = &task.title;
    if task.is_open() && task.resolved.is_some() {
        return Some(Refused::Tool(format!(
            "{title:?} is still open, so there is nothing to reopen.{}",
            chores::said_done_way_out(task)
        )));
    }
    if task.is_open() {
        return Some(Refused::Tool(format!(
            "{title:?} is open, so there is nothing to reopen: say what you found with \
             `task_note`."
        )));
    }
    if task.status == tisty_core::model::Status::Dropped {
        let how = match task.dropped_by_agent() {
            true => "by an agent, not by the person —",
            false => "— the person decided not to do it —",
        };
        return Some(Refused::Tool(format!(
            "{title:?} was dropped {how} and only they bring it back. If they ask you, \
             `task_create` it again with `again`."
        )));
    }
    if task.repeat.is_some() || task.after.is_some() {
        return Some(Refused::Tool(format!(
            "{title:?} is a turn of something that repeats: reopening it would take back the turn \
             after it, and the next one comes anyway. What is left goes in a new task naming \
             this one."
        )));
    }
    if let Some(whole) = task.part_of.and_then(|at| state.tasks.get(&at))
        && !whole.is_open()
    {
        return Some(Refused::Tool(format!(
            "{title:?} is a part of {:?}, which is closed too: ask to reopen that one, \
             [{}].",
            whole.title, whole.id
        )));
    }
    if let Some(asked) = &task.reopen_asked {
        return Some(Refused::Tool(format!(
            "Reopening {title:?} was asked on {} and waits for the person: asking again would \
             only stack another entry on its journal.",
            when(asked.at)
        )));
    }
    if task.left_closed {
        return Some(Refused::Tool(format!(
            "The person was asked to reopen {title:?} and left it closed. What is still left \
             goes in a new task with `task_create`, naming this one by its title and the day it \
             closed."
        )));
    }
    None
}
