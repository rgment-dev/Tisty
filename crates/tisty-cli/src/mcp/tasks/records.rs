mod after_closing;
mod asking;
mod committing;
mod filing;
mod finding;
mod moving;
mod wording;

use super::chores::step_noted;
use super::saying::git_label;
use super::task_notes::too_long_a_note;
use crate::mcp::kept::asked::text;
use crate::mcp::kept::layer_refs::Refs;
use crate::mcp::kept::mistaken::not_a_task_id;
use crate::mcp::kept::naming_tasks::gone;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::store_opened::opened;
use serde_json::{Value, json};
use tisty_core::Paths;
use tisty_core::event::{LogAdd, Op};
use tisty_core::model::{StepId, StepStage, TaskId};
use ulid::Ulid;

use after_closing::after_closing;
use asking::asked;
use committing::{commit_placed, git_asked, placed_said};
use filing::fresh;
use finding::{by_link, held_record, met_by_branch};
use moving::moved_on;

pub(in crate::mcp) fn filed(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let Some(body) = text(args, "body") else {
        return Err(Refused::Tool(
            "a record needs a `body`: its first line names it, and the rest says why.".into(),
        ));
    };
    let Some(said) = text(args, "task") else {
        return Err(Refused::Tool("a record needs a `task` id.".into()));
    };
    let mut asked = asked(args)?;
    let (state, store) = opened(paths)?;
    let Ok(id) = said.parse::<TaskId>() else {
        return Err(Refused::Tool(not_a_task_id(&state, &said)));
    };
    let Some(task) = state.tasks.get(&id).filter(|one| !one.hidden) else {
        return Err(gone(&state, &said));
    };
    if let Some(why) = too_long_a_note(&state, task, &body, false) {
        return Err(why);
    }
    let refs = Refs::of(task);
    let held = held_record(task, &refs, &asked)?;
    if !task.is_open() {
        return after_closing(store, task, &refs, held, &asked, args, &body);
    }
    // Met by its branch alone, a record is moved, never renamed: only its `ref` names which to rename.
    let by_branch = asked.by_ref.is_none() && held.is_some() && by_link(task, &asked).is_none();
    let kept_title = match by_branch {
        true => asked
            .title
            .take()
            .filter(|said| held.is_some_and(|one| one.title != *said)),
        false => None,
    };
    let step = match text(args, "step") {
        Some(one) => Some(step_noted(task, &one)?.id),
        None => None,
    };
    let replaces = super::task_state::replacing(&state, task, args)?;
    let note = |step: Option<StepId>| Op::TaskLog {
        id,
        d: LogAdd::new(Ulid::generate(), body.clone())
            .in_zone(jiff::tz::TimeZone::system().iana_name().map(str::to_string))
            .replacing(replaces)
            .on_step(step),
    };
    // A record on a step to do starts it, as a plain note does, so the answer says so.
    let landed = match held {
        Some(record) => step.or(record.step),
        None => step,
    };
    let begun = landed
        .and_then(|one| task.step(one))
        .filter(|one| task.stage_of(one) == StepStage::Todo)
        .map(|one| one.text.clone());
    let placed = commit_placed(paths, task, held, &asked)?;
    let git = git_asked(&asked, held);
    let answer = match held {
        Some(record) => moved_on(
            store,
            task,
            &refs,
            record,
            &asked,
            note(step.or(record.step)),
        ),
        None => fresh(store, task, &asked, step, &body, note(step)),
    }?;
    let answer = match begun {
        Some(text) => begun_told(answer, &text),
        None => answer,
    };
    let answer = match placed {
        Some((line, at)) => placed_said(answer, &line, at),
        None => answer,
    };
    let answer = match (by_branch, held) {
        (true, Some(record)) => met_by_branch(answer, &refs, record, kept_title.as_deref()),
        _ => answer,
    };
    Ok(git_label::filed(paths, git, answer))
}

fn begun_told(mut answer: Value, step: &str) -> Value {
    let line = format!(" The step {step:?} now reads as begun.");
    for at in ["/content/0/text", "/structuredContent/said"] {
        if let Some(Value::String(text)) = answer.pointer_mut(at) {
            text.push_str(&line);
        }
    }
    if let Some(fields) = answer["structuredContent"].as_object_mut() {
        fields.insert("step_begun".into(), json!(true));
    }
    answer
}
