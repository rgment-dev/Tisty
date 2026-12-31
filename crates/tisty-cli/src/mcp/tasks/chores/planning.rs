use serde_json::{Value, json};
use tisty_core::api::tasks::stages;
use tisty_core::event::{Op, StepAdd};
use tisty_core::{Paths, Pen, State};
use ulid::Ulid;

use crate::mcp::kept::asked::{strings, text};
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::refused::{Refused, moved};
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::told;
use crate::mcp::kept::within_reach::{already_said_done, reaching, still_in_sight};
use crate::mcp::kept::worded;
use tisty_core::order;

pub(in crate::mcp) fn plan(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let Some(said) = text(args, "task") else {
        return Err(Refused::Tool("planning needs a `task` id.".into()));
    };
    let steps = strings(args, "steps")?;
    if steps.is_empty() {
        return Err(Refused::Tool(
            "planning needs `steps`, the checklist to add, one string each.".into(),
        ));
    }
    steps_fit(&steps)?;
    let (state, mut store) = opened(paths)?;
    let (id, task) = reaching(&state, &said)?;
    if let Some(refusal) = already_said_done(task, "adding a step") {
        return Err(refusal);
    }
    let mut ops = Vec::with_capacity(steps.len());
    let mut order = state.step_order_between(id, task.steps.last().map(|s| s.id), None);
    for one in &steps {
        ops.push(Op::StepAdd {
            id,
            d: StepAdd {
                step: Ulid::generate(),
                text: one.clone(),
                order: order.clone(),
            },
        });
        order = order::after(&order);
    }
    let written = store
        .write_unless(ops, |events| {
            let held = State::replay(events);
            held.tasks
                .get(&id)
                .is_none_or(|now| !still_in_sight(now) || now.resolved.is_some())
        })
        .map_err(hitch)?;
    if written.is_none() {
        return Err(moved(task));
    }
    let _ = worded::worded(paths, &mut store, id, |was, now| {
        Some(stages::ticked(now, was))
    });
    Ok(told(
        format!("Planned {} step(s) on {:?}.", steps.len(), task.title),
        json!({ "id": id.to_string(), "title": task.title, "added": steps.len() }),
    ))
}

pub(in crate::mcp) fn steps_fit(steps: &[String]) -> Result<(), Refused> {
    match steps.iter().find(|one| !tisty_core::model::step_fits(one)) {
        Some(long) => Err(Refused::Tool(format!(
            "a step is at most {} characters, and {long:?} is longer. Nothing was written. A step \
             that needs more is a task of its own: write the short step, and put the rest in \
             the task's description.",
            tisty_core::model::STEP_AT_MOST
        ))),
        None => Ok(()),
    }
}
