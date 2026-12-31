use serde_json::{Value, json};
use tisty_core::api::tasks::task_docs;
use tisty_core::event::{Body, Op, TaskPatch};
use tisty_core::model::TaskId;
use tisty_core::{Paths, Pen, State};

use crate::mcp::kept::asked::{moments, text};
use crate::mcp::kept::ended::history;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::mistaken::not_a_task_id;
use crate::mcp::kept::naming_tasks::gone;
use crate::mcp::kept::refused::{Refused, moved};
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::told;
use crate::mcp::kept::within_reach::{already_said_done, reaching, still_in_sight};
use crate::mcp::kept::{naming_tasks, worded};
use crate::mcp::tasks::filed_said;

pub(in crate::mcp) fn remind(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let Some(said) = text(args, "task") else {
        return Err(Refused::Tool("a reminder needs a `task` id.".into()));
    };
    let bells = moments(args, "at")?;
    if bells.is_empty() {
        return Err(Refused::Tool(
            "a reminder needs `add_reminders`, a day and an hour like 2026-08-31T09:00.".into(),
        ));
    }
    let (state, mut store) = opened(paths)?;
    let Ok(id) = said.parse::<TaskId>() else {
        return Err(Refused::Tool(not_a_task_id(&state, &said)));
    };
    let Some(task) = state.tasks.get(&id).filter(|one| !one.put_away()) else {
        return Err(gone(&state, &said));
    };
    if !task.is_open() {
        return Err(history(task));
    }
    let mut all = task.reminders.clone();
    let mut added = 0;
    for one in bells {
        if !all.iter().any(|kept| kept.at == one.at) {
            all.push(one);
            added += 1;
        }
    }
    if added == 0 {
        return Ok(told(
            format!("{:?} was already set to ring then.", task.title),
            json!({ "id": id.to_string(), "title": task.title, "added": false }),
        ));
    }
    all.sort_by_key(|one| one.at);
    let rings = Op::TaskUpdate {
        id,
        d: TaskPatch {
            reminders: Some(all.clone()),
            ..Default::default()
        },
    };
    naming_tasks::landing(&mut store, id, vec![rings])?;
    Ok(told(
        format!("{:?} will ring {added} time(s) more.", task.title),
        json!({
            "id": id.to_string(),
            "title": task.title,
            "added": true,
            "reminders": all.iter().map(|one| one.at.to_string()).collect::<Vec<_>>(),
        }),
    ))
}

pub(in crate::mcp) fn describe(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let Some(said) = text(args, "task") else {
        return Err(Refused::Tool("describing needs a `task` id.".into()));
    };
    let Some(body) = text(args, "body") else {
        return Err(Refused::Tool(
            "describing needs `description`, in the Tisty language.".into(),
        ));
    };
    let (state, mut store) = opened(paths)?;
    let (id, task) = reaching(&state, &said)?;
    if let Some(why) = already_said_done(task, "writing a description") {
        return Err(why);
    }
    let had = task.description.clone();
    let written = store
        .write_unless(
            vec![Op::TaskDescribe {
                id,
                d: Body {
                    body: Some(body.clone()),
                },
            }],
            |events| {
                let held = State::replay(events);
                held.tasks.get(&id).is_none_or(|now| {
                    !still_in_sight(now) || now.resolved.is_some() || now.description != had
                })
            },
        )
        .map_err(hitch)?;
    if written.is_none() {
        return Err(moved(task));
    }
    let page = worded::worded(paths, &mut store, id, |was, _| {
        Some(task_docs::described(was, &body))
    });
    let (said_was, was) = filed_said::replaced(had.as_deref());
    Ok(told(
        format!("Described {:?}{said_was}.{page}", task.title),
        json!({ "id": id.to_string(), "title": task.title, "was": was }),
    ))
}
