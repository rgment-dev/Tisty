use serde_json::{Value, json};
use tisty_core::api::tasks::record_link::record_id;
use tisty_core::event::{Op, RecordAdd, Restage};
use tisty_core::model::{Record, RecordStage, Task};
use tisty_core::{Pen, State, Store};

use super::asking::{Asked, fits};
use super::filing::note_body;
use super::finding::same_link;
use super::wording::{kind_said, stage_word};
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::layer_refs::Refs;
use crate::mcp::kept::refused::{Refused, moved};
use crate::mcp::kept::telling::told;
use crate::mcp::kept::within_reach::still_in_sight;

pub(super) fn moved_on(
    mut store: Store,
    task: &Task,
    refs: &Refs,
    record: &Record,
    asked: &Asked,
    note: Op,
) -> Result<Value, Refused> {
    let named = refs.of_id(record.id);
    if asked.kind.is_some_and(|kind| kind != record.kind) {
        return Err(Refused::Tool(format!(
            "{named} is a {}, and `kind` only files a new record: leave it out to move this one, \
             or file the other without `ref`. Nothing was written.",
            kind_said(record.kind)
        )));
    }
    if let (Some(had), Some(said)) = (&record.url, &asked.url)
        && !same_link(had, said)
        && record_id(task.id, had) != record_id(task.id, said)
    {
        return Err(Refused::Tool(format!(
            "{named} keeps its link, {had}: a pull request at another address is a new record, \
             filed without `ref`. Nothing was written."
        )));
    }
    fits(record.kind, asked)?;
    let id = task.id;
    let rid = record.id;
    let linked = (asked.url.is_some() && record.url.is_none())
        || (asked.repo.is_some() && record.repo.is_none());
    let renamed = asked
        .title
        .as_deref()
        .is_some_and(|title| title != record.title);
    let moving = match linked || renamed {
        true => Op::TaskRecord {
            id,
            d: linked_now(record, asked, note_body(&note)),
        },
        false => Op::RecordStage {
            id,
            d: restage(record, asked, note_body(&note)),
        },
    };
    let ops = vec![moving, note];
    let written = store
        .write_unless(ops, |events| {
            State::replay(events)
                .tasks
                .get(&id)
                .is_none_or(|now| !still_in_sight(now) || now.record(rid).is_none())
        })
        .map_err(hitch)?;
    if written.is_none() {
        return Err(moved(task));
    }
    let mut said = match record.stage == asked.stage {
        true => format!(
            "{named} of {:?} stays {}; this note is its why now.",
            task.title,
            stage_word(asked.stage)
        ),
        false => format!(
            "Moved {named} of {:?} from {} to {}.",
            task.title,
            stage_word(record.stage),
            stage_word(asked.stage)
        ),
    };
    let opened = record.is_branch() && asked.url.is_some();
    if opened {
        said.push_str(&format!(
            " It was a branch with no pull request; it is the pull request {} now.",
            asked.url.as_deref().unwrap_or_default()
        ));
    }
    match (linked, renamed) {
        (_, true) => said.push_str(&format!(
            " Its title is now {:?}.",
            asked.title.as_deref().unwrap_or_default()
        )),
        (true, false) if opened => said.push_str(" Its title stays."),
        (true, false) => said.push_str(" It has its link now; its title stays."),
        (false, false) => {}
    }
    said.push_str(&swapped(record, asked));
    said.push_str(&step_left(task, refs, record, asked.stage));
    let mut kept = json!({
        "id": id.to_string(),
        "title": task.title,
        "record": named,
        "kind": record.kind,
        "stage": asked.stage,
        "was": record.stage,
    });
    if record.is_branch() && asked.url.is_none() {
        kept["published"] = json!("branch");
    }
    Ok(told(said, kept))
}

// A branch or commit sent again replaces the one kept, so the answer names what it replaced.
fn swapped(record: &Record, asked: &Asked) -> String {
    let mut said = String::new();
    for (name, had, now) in [
        ("branch", &record.branch, &asked.branch),
        ("commit", &record.commit, &asked.commit),
    ] {
        match (had, now) {
            (Some(had), Some(now)) if had != now => {
                said.push_str(&format!(" Its {name} is now `{now}`, in place of `{had}`."));
            }
            (None, Some(now)) => said.push_str(&format!(" Its {name} is `{now}`.")),
            _ => {}
        }
    }
    said
}

fn restage(record: &Record, asked: &Asked, why: String) -> Restage {
    Restage {
        record: record.id,
        stage: asked.stage,
        why: Some(why),
        branch: asked.branch.clone(),
        commit: asked.commit.clone(),
    }
}

fn linked_now(record: &Record, asked: &Asked, why: String) -> RecordAdd {
    let title = asked.title.clone().unwrap_or_else(|| record.title.clone());
    let mut add = RecordAdd::new(record.id, record.kind, title, asked.stage);
    add.step = record.step;
    add.url = asked.url.clone().or_else(|| record.url.clone());
    add.why = Some(why);
    add.repo = asked.repo().or_else(|| record.repo.clone());
    add.branch = asked.branch.clone().or_else(|| record.branch.clone());
    add.commit = asked.commit.clone().or_else(|| record.commit.clone());
    add
}

// A record closed on a step still open says what the step may want, once, when it moves.
fn step_left(task: &Task, refs: &Refs, record: &Record, stage: RecordStage) -> String {
    if record.stage == stage || !matches!(stage, RecordStage::Merged | RecordStage::Discarded) {
        return String::new();
    }
    let Some(step) = record
        .step
        .and_then(|one| task.step(one))
        .filter(|one| one.open())
    else {
        return String::new();
    };
    let others_open = task
        .records
        .iter()
        .any(|one| one.id != record.id && one.step == Some(step.id) && one.stage.open());
    if others_open {
        return String::new();
    }
    let at = format!("{:?} ({})", step.text, refs.of_id(step.id));
    match stage {
        RecordStage::Merged => format!(
            " Its step {at} is still open: tick it with `task_edit_steps` if the merge was all \
             it asked."
        ),
        _ => format!(
            " Its step {at} is still open: discard or reword it if nothing replaces this {}.",
            kind_said(record.kind)
        ),
    }
}
