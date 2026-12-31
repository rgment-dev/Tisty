use serde_json::{Value, json};
use tisty_core::Paths;
use tisty_core::api::tasks::mother;
use tisty_core::event::{LogAdd, Op};
use tisty_core::model::StepStage;
use ulid::Ulid;

use super::let_go::seen_task;
use super::proposed::SUGGESTED_LABEL_WORDS;
use crate::mcp::kept::asked::text;
use crate::mcp::kept::ended::history;
use crate::mcp::kept::layer_refs::Refs;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::shown::when;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::told;
use crate::mcp::kept::{naming_tasks, unpathing};
use crate::mcp::tasks::step_named::step_noted;
use crate::mcp::tasks::task_notes::too_long_a_note;
use crate::mcp::tasks::task_state;

pub(in crate::mcp) fn note(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let Some(body) = text(args, "body") else {
        return Err(Refused::Tool("a note needs a `body`.".into()));
    };
    let Some(said) = text(args, "task") else {
        return Err(Refused::Tool("a note needs a `task` id.".into()));
    };
    let (state, mut store) = opened(paths)?;
    let (id, task) = seen_task(&state, &said)?;
    if !task.is_open() {
        return Err(history(task));
    }
    if let Some(why) = too_long_a_note(&state, task, &body, false) {
        return Err(why);
    }
    let replaces = task_state::replacing(&state, task, args)?;
    let step = match text(args, "step") {
        Some(one) => Some(step_noted(task, &one)?),
        None => None,
    };

    let important = args.get("important").and_then(Value::as_bool) == Some(true);
    let was_todo = step.is_some_and(|one| task.stage_of(one) == StepStage::Todo);
    let first = mother::first_line_of(&body);
    let zone = jiff::tz::TimeZone::system();
    let noted = Ulid::generate();
    let mut ops = vec![Op::TaskLog {
        id,
        d: LogAdd::new(noted, body)
            .in_zone(zone.iana_name().map(str::to_string))
            .replacing(replaces)
            .on_step(step.map(|one| one.id)),
    }];
    // Written with the note in one batch, so the mark never lands on a note not there yet.
    if important {
        ops.push(Op::TaskMark {
            id,
            d: tisty_core::event::Mark::new(noted, true),
        });
    }
    naming_tasks::landing(&mut store, id, ops)?;
    let mut kept = json!({ "id": id.to_string(), "title": task.title, "note": noted.to_string() });
    if important {
        kept["important"] = json!(true);
    }
    if let Some(step) = step {
        kept["step"] = json!(Refs::of(task).of_id(step.id));
    }
    let said = match replaces.and_then(|old| task.entry(old)) {
        Some(old) => {
            kept["replaces"] = json!(old.id.to_string());
            format!(
                "Noted on {:?}, replacing the note of {}: it stays in the history, read as replaced.",
                task.title,
                when(old.at)
            )
        }
        None => format!("Noted on {:?}.", task.title),
    };
    let said = match step {
        Some(step) if was_todo && !important => {
            kept["step_begun"] = json!(true);
            format!(
                "{said} It is on the step {:?}, which now reads as begun.",
                step.text
            )
        }
        Some(step) if was_todo => format!(
            "{said} It is on the step {:?}, which stays not begun: an important note does not \
             start it.",
            step.text
        ),
        Some(step) => format!("{said} It is on the step {:?}.", step.text),
        None => said,
    };
    // A heading of a few words in bold opens many a note: only a short label suggests the mark.
    let label = mother::label_of(&first)
        .filter(|label| label.split_whitespace().count() <= SUGGESTED_LABEL_WORDS);
    let said = match (important, label) {
        (true, _) => format!(
            "{said} Marked important: the index lists it under «Marked important» by its first line."
        ),
        // Only said, never done: the mark stays a hand's choice.
        (false, Some(label)) => {
            kept["label"] = json!(label);
            format!(
                "{said} It opens with the label «{label}»: if it is a decision, a block or a root \
                 cause, `task_edit_steps` (`action: \"important\"`) with this note's id marks it, \
                 so the index names it by its first line and its mother among its parts' key notes."
            )
        }
        (false, None) => said,
    };
    Ok(told(said, kept))
}

/// A note's paths outside backticks read back as [path]: its answer says so while it can be reworded.
pub(in crate::mcp) fn unpathed_told(mut answer: Value, body: &str) -> Value {
    let many = unpathed_on_read(body);
    if many == 0 {
        return answer;
    }
    let paths = match many {
        1 => "1 path outside backticks".to_string(),
        _ => format!("{many} paths outside backticks"),
    };
    let told = format!(
        " {paths} will read back as [path]; reword the note with them in backticks to keep them."
    );
    for at in ["/content/0/text", "/structuredContent/said"] {
        if let Some(Value::String(text)) = answer.pointer_mut(at) {
            text.push_str(&told);
        }
    }
    if let Some(fields) = answer["structuredContent"].as_object_mut() {
        fields.insert("unpathed".into(), json!(many));
    }
    answer
}

/// The paths a read will mask: those written outside backticks and fences.
fn unpathed_on_read(body: &str) -> usize {
    let marks = |text: &str| text.matches(unpathing::PATH_MARK).count();
    marks(&unpathing::unpathed_body(body)).saturating_sub(marks(body))
}
