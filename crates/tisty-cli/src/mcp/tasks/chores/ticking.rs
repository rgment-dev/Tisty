use serde_json::{Value, json};
use tisty_core::api::tasks::{stages, up_next};
use tisty_core::event::{Op, StepRef};
use tisty_core::{Paths, Pen, State};

use super::coming_next::{part_up_next, up_next_named};
use super::said_done::proof_asked;
use super::vouching::{unsay, vouch};
use crate::mcp::kept::asked::{strings, text};
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::refused::{Refused, moved};
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::told;
use crate::mcp::kept::within_reach::{already_said_done, reaching, still_in_sight};
use crate::mcp::kept::{who_leads, worded};
use crate::mcp::tasks::saying;
use crate::mcp::tasks::step_named::steps_named;

pub(in crate::mcp) fn tick(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let (said, wanted) = steps_asked(args, "ticking", "each step you did")?;
    let (state, mut store) = opened(paths)?;
    let (id, task) = reaching(&state, &said)?;
    who_leads::may_state(paths, id, &task.title)?;
    if !state.agents_own(task) {
        return vouch(store, id, task, &wanted);
    }
    if let Some(refusal) = already_said_done(task, "ticking") {
        return Err(refusal);
    }
    let chosen = steps_named(task, &wanted, "ticked", |step| !step.done)?;
    let (already, fresh): (Vec<&tisty_core::model::Step>, Vec<&tisty_core::model::Step>) =
        chosen.iter().partition(|step| step.done);
    if !fresh.is_empty() {
        let ids: Vec<tisty_core::model::StepId> = fresh.iter().map(|step| step.id).collect();
        let ops = ids
            .iter()
            .map(|step| Op::StepDone {
                id,
                d: StepRef { step: *step },
            })
            .collect();
        // Judged again under the lock: a step the person ticked meanwhile is not ticked twice.
        let written = store
            .write_unless(ops, |events| {
                let held = State::replay(events);
                held.tasks.get(&id).is_none_or(|now| {
                    !still_in_sight(now)
                        || now.resolved.is_some()
                        || now
                            .steps
                            .iter()
                            .any(|step| step.done && ids.contains(&step.id))
                })
            })
            .map_err(hitch)?;
        if written.is_none() {
            return Err(moved(task));
        }
        let _ = worded::worded(paths, &mut store, id, |was, now| {
            Some(stages::ticked(now, was))
        });
    }
    let left = task
        .steps
        .iter()
        .filter(|step| ahead(step) && !fresh.iter().any(|one| one.id == step.id))
        .count();
    let mut ticked = task.clone();
    for step in ticked
        .steps
        .iter_mut()
        .filter(|step| fresh.iter().any(|one| one.id == step.id))
    {
        step.done = true;
        step.dropped = None;
    }
    let up_next = up_next_named(&state, &ticked);
    let raised_again = up_next::up_next_step(&state, &ticked).is_some_and(|step| !step.open());
    let mut said = match fresh.len() {
        0 => format!("Nothing new ticked on {:?}: ", task.title),
        n => format!("Ticked {n} step(s) on {:?}. ", task.title),
    };
    for step in fresh.iter().filter(|step| step.dropped.is_some()) {
        said.push_str(&format!(
            "{:?} was discarded; ticking it says it was done after all, and it is no longer \
             discarded. ",
            step.text
        ));
    }
    if !already.is_empty() {
        said.push_str(&format!("{} ticked already. ", already.len()));
    }
    let parts = saying::open_parts(&state, id);
    said.push_str(&match (left, &up_next) {
        (0, Some(up_next)) if raised_again => format!(
            "None left unticked, but up next is {up_next:?}: set that right before \
             `task_resolve`."
        ),
        (0, _) if parts > 0 => format!(
            "None left here, but {parts} part(s) of yours are still open: say each done with \
             `task_resolve` as you finish it, or hand the person's to them with `task_edit_steps` \
             (`action: \"remove\"`, `to_person: true`); then this one."
        ),
        (0, _) => format!(
            "None left. If another round, a review or a fix is planned, add it as steps with \
             `task_edit_steps` (`action: \"add\"`). Once the whole task is done and proven, call \
             `task_resolve` (`outcome: \"done\"`), {}. Do not wait for merging; say plainly what \
             is not published.",
            proof_asked(&state, task)
        ),
        (_, Some(_)) if let Some(part) = part_up_next(&state, &ticked) => {
            format!("{left} still unticked; up next: {part}.")
        }
        (_, Some(up_next)) => format!("{left} still unticked; up next: {up_next:?}."),
        (_, None) => format!("{left} still unticked."),
    });
    Ok(told(
        said,
        json!({
            "id": id.to_string(),
            "title": task.title,
            "ticked": fresh.len(),
            "already": already.len(),
            "left": left,
            "up_next": up_next,
        }),
    ))
}

pub(in crate::mcp) fn untick(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let (said, wanted) = steps_asked(args, "unticking", "each step an agent ticked by mistake")?;
    let (state, mut store) = opened(paths)?;
    let (id, task) = reaching(&state, &said)?;
    let its_own_ticks = |step: &tisty_core::model::Step| step.done && step.by_agent;
    let only_its_own_ticks = steps_named(task, &wanted, "unticked", its_own_ticks)
        .is_ok_and(|chosen| chosen.iter().all(|step| its_own_ticks(step)));
    if !state.agents_own(task) && !only_its_own_ticks {
        return unsay(store, id, task, &wanted);
    }
    if let Some(refusal) = already_said_done(task, "unticking") {
        return Err(refusal);
    }
    let chosen = steps_named(task, &wanted, "unticked", |step| step.by_agent)?;
    if let Some(step) = chosen.iter().find(|step| step.done && !step.by_agent) {
        return Err(Refused::Tool(format!(
            "{:?} was ticked by the person, and taking it back is theirs; nothing was \
             unticked. Say what you found with `task_note`.",
            step.text
        )));
    }
    let (fresh, already): (Vec<&tisty_core::model::Step>, Vec<&tisty_core::model::Step>) =
        chosen.iter().partition(|step| step.done);
    if !fresh.is_empty() {
        let ids: Vec<tisty_core::model::StepId> = fresh.iter().map(|step| step.id).collect();
        let ops = ids
            .iter()
            .map(|step| Op::StepUndone {
                id,
                d: StepRef { step: *step },
            })
            .collect();
        let written = store
            .write_unless(ops, |events| {
                let held = State::replay(events);
                held.tasks.get(&id).is_none_or(|now| {
                    !still_in_sight(now)
                        || now.resolved.is_some()
                        || !ids.iter().all(|one| {
                            now.step(*one)
                                .is_some_and(|step| step.done && step.by_agent)
                        })
                })
            })
            .map_err(hitch)?;
        if written.is_none() {
            return Err(moved(task));
        }
        let _ = worded::worded(paths, &mut store, id, |was, now| {
            Some(stages::ticked(now, was))
        });
    }
    let left = task.steps.iter().filter(|step| ahead(step)).count() + fresh.len();
    let mut said = match fresh.len() {
        0 => format!("Nothing unticked on {:?}: ", task.title),
        n => format!("Unticked {n} step(s) on {:?}. ", task.title),
    };
    if !already.is_empty() {
        said.push_str(&format!("{} were not ticked. ", already.len()));
    }
    said.push_str(&format!("{left} unticked now."));
    Ok(told(
        said,
        json!({
            "id": id.to_string(),
            "title": task.title,
            "unticked": fresh.len(),
            "already": already.len(),
            "left": left,
        }),
    ))
}

/// The task and the steps a call names, `step` standing for a list of one.
pub(in crate::mcp) fn steps_asked(
    args: &Value,
    doing: &str,
    which: &str,
) -> Result<(String, Vec<String>), Refused> {
    let Some(said) = text(args, "task") else {
        return Err(Refused::Tool(format!("{doing} needs a `task` id.")));
    };
    let mut wanted = strings(args, "steps")?;
    if let Some(one) = text(args, "step") {
        wanted.push(one);
    }
    if wanted.is_empty() {
        return Err(Refused::Tool(format!(
            "{doing} needs `steps`: the text of {which}, as `workspace_read` shows it (`step` for one)."
        )));
    }
    Ok((said, wanted))
}

// A step set aside is neither done nor left, so ticking around it never counts it.
pub(super) fn ahead(step: &tisty_core::model::Step) -> bool {
    !step.done && step.dropped.is_none()
}
