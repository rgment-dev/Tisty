use serde_json::{Value, json};
use tisty_core::event::{Op, StepRef};
use tisty_core::model::{Task, TaskId};
use tisty_core::{Pen, State, Store};

use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::refused::{Refused, moved};
use crate::mcp::kept::telling::told;
use crate::mcp::kept::within_reach::{already_said_done, still_in_sight};
use crate::mcp::tasks::step_named::steps_named;

// The person may not look for days, so the step waits unticked rather than ticked in their name.
pub(super) fn vouch(
    mut store: Store,
    id: TaskId,
    task: &Task,
    wanted: &[String],
) -> Result<Value, Refused> {
    if let Some(refusal) = already_said_done(task, "saying steps are done") {
        return Err(refusal);
    }
    let chosen = steps_named(task, wanted, "said done", |step| step.open())?;
    let read: Vec<(tisty_core::model::StepId, String)> = chosen
        .iter()
        .filter(|step| step.open())
        .map(|step| (step.id, step.text.clone()))
        .collect();
    let fresh: Vec<tisty_core::model::StepId> = read.iter().map(|(step, _)| *step).collect();
    if fresh.is_empty() {
        return Err(Refused::Tool(format!(
            "Every step you named on {:?} is ticked already or already carries your word, so \
             there is nothing more to say.",
            task.title
        )));
    }
    worded(
        &mut store,
        task,
        &fresh,
        |step| Op::StepSaid { id, d: step },
        |now| {
            read.iter().all(|(step, text)| {
                now.step(*step)
                    .is_some_and(|one| one.open() && &one.text == text)
            })
        },
    )?;
    let left = task.steps.iter().filter(|step| step.open()).count() - fresh.len();
    Ok(told(
        format!(
            "Said {} step(s) of {:?} are done. It is the person's own task, so they stay unticked \
             until the person takes your word; call `task_resolve` (`outcome: \"done\"`) when the \
             whole of it is done. {left} step(s) not spoken for.",
            fresh.len(),
            task.title
        ),
        json!({
            "id": id.to_string(),
            "title": task.title,
            "said": fresh.len(),
            "ticked": 0,
            "left": left,
        }),
    ))
}

// Judged again under the lock: a word holds only for the steps as they were read.
pub(super) fn worded(
    store: &mut Store,
    task: &Task,
    steps: &[tisty_core::model::StepId],
    op: impl Fn(StepRef) -> Op,
    still: impl Fn(&Task) -> bool,
) -> Result<(), Refused> {
    let id = task.id;
    let ops = steps
        .iter()
        .map(|step| op(StepRef { step: *step }))
        .collect();
    let written = store
        .write_unless(ops, |events| {
            State::replay(events)
                .tasks
                .get(&id)
                .is_none_or(|now| !still_in_sight(now) || now.resolved.is_some() || !still(now))
        })
        .map_err(hitch)?;
    match written {
        Some(_) => Ok(()),
        None => Err(moved(task)),
    }
}

pub(super) fn unsay(
    mut store: Store,
    id: TaskId,
    task: &Task,
    wanted: &[String],
) -> Result<Value, Refused> {
    if let Some(refusal) = already_said_done(task, "taking back a word on its steps") {
        return Err(refusal);
    }
    let chosen = steps_named(task, wanted, "taken back", |step| step.said)?;
    let gone: Vec<tisty_core::model::StepId> = chosen
        .iter()
        .filter(|step| step.said)
        .map(|step| step.id)
        .collect();
    if gone.is_empty() {
        return Err(Refused::Tool(format!(
            "No step you named on {:?} carries your word: a tick the person gave is theirs, and a \
             step you never said was done has nothing to take back.",
            task.title
        )));
    }
    worded(
        &mut store,
        task,
        &gone,
        |step| Op::StepUnsaid { id, d: step },
        |now| {
            gone.iter()
                .all(|step| now.step(*step).is_some_and(|one| one.said))
        },
    )?;
    Ok(told(
        format!(
            "Took back your word on {} step(s) of {:?}; the person's ticks are theirs.",
            gone.len(),
            task.title
        ),
        json!({ "id": id.to_string(), "title": task.title, "unsaid": gone.len() }),
    ))
}
