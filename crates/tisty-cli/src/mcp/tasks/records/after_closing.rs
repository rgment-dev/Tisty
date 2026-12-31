use serde_json::{Value, json};
use tisty_core::api::tasks::layered;
use tisty_core::event::{Op, Restage};
use tisty_core::model::{Record, Task};
use tisty_core::{Pen, State, Store};

use super::asking::Asked;
use super::wording::stage_word;
use crate::mcp::kept::asked::text;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::layer_refs::Refs;
use crate::mcp::kept::refused::{Refused, moved};
use crate::mcp::kept::telling::told;

pub(super) fn after_closing(
    mut store: Store,
    task: &Task,
    refs: &Refs,
    held: Option<&Record>,
    asked: &Asked,
    args: &Value,
    body: &str,
) -> Result<Value, Refused> {
    let closed = format!(
        "{:?} is closed, so only a record it already has, still open, moves now: to `failed`, \
         `fixed`, `merged` or `discarded`, without reopening it, and nothing else is written on it.",
        task.title
    );
    let Some(record) = held else {
        return Err(Refused::Tool(format!(
            "{closed} It has no such record; send its `ref` or its `url`."
        )));
    };
    let named = refs.of_id(record.id);
    if text(args, "step").is_some() || text(args, "replaces").is_some() {
        return Err(Refused::Tool(format!(
            "{closed} Leave `step` and `replaces` out."
        )));
    }
    if asked.pull_only()
        || asked
            .title
            .as_deref()
            .is_some_and(|one| one != record.title)
    {
        return Err(Refused::Tool(format!(
            "{closed} Its title, repo, branch and commit stay as they were: leave them out."
        )));
    }
    let d = Restage {
        record: record.id,
        stage: asked.stage,
        why: Some(body.to_string()),
        branch: None,
        commit: None,
    };
    if !layered::ends_after_closing(task.hidden, Some(record), &d) {
        return Err(Refused::Tool(match record.stage.open() {
            false => format!("{closed} {named} is {} already.", stage_word(record.stage)),
            true => format!("{closed} {named} cannot go to {}.", stage_word(asked.stage)),
        }));
    }
    let id = task.id;
    let check = d.clone();
    let written = store
        .write_unless(vec![Op::RecordStage { id, d }], |events| {
            State::replay(events).tasks.get(&id).is_none_or(|now| {
                now.is_open()
                    || !layered::ends_after_closing(now.hidden, now.record(check.record), &check)
            })
        })
        .map_err(hitch)?;
    if written.is_none() {
        return Err(moved(task));
    }
    Ok(told(
        format!(
            "Moved {named} of {:?} from {} to {}; the task stays closed, as it was.",
            task.title,
            stage_word(record.stage),
            stage_word(asked.stage)
        ),
        json!({
            "id": id.to_string(),
            "title": task.title,
            "record": named,
            "kind": record.kind,
            "stage": asked.stage,
            "was": record.stage,
            "closed": true,
        }),
    ))
}
