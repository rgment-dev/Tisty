use serde_json::Value;
use tisty_core::Paths;

pub(in crate::mcp) use super::super::kept::guide_address::GUIDE;
pub(in crate::mcp) use super::super::kept::naming_tasks::{
    UNPATHED, facts_line, gone, how_it_ended, kept_here, landing, list_of, named_task, placed,
    standing,
};
use crate::mcp::asked::text;
use crate::mcp::task_reading::ASKED_AT_MOST;
use crate::mcp::{Refused, papers};

mod at_a_glance;
mod catching_up;
mod in_brief;
mod moves_told;
mod task_read;
mod unchanged;

pub(in crate::mcp) use at_a_glance::counted_tags;
pub(in crate::mcp) use catching_up::catch_up;
pub(in crate::mcp) use in_brief::{brief, standing_of};
use task_read::read_task;

const TASK_ONLY: [&str; 4] = ["fields", "notes", "ref", "full"];
const DOC_ONLY: [&str; 9] = [
    "section", "from", "to", "chars", "cursor", "as", "marks", "versions", "version",
];

pub(in crate::mcp) fn read(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let (only, other) = match (text(args, "task"), text(args, "doc")) {
        (Some(_), Some(_)) => {
            return Err(Refused::Tool(
                "`workspace_read` reads one thing at a time: a `task` or a `doc`, not both.".into(),
            ));
        }
        (None, None) => {
            return Err(Refused::Tool(
                "`workspace_read` needs a `task` id or a `doc` id; `workspace_search` finds either."
                    .into(),
            ));
        }
        (Some(_), None) => (&DOC_ONLY[..], "a `doc`"),
        (None, Some(_)) => (&TASK_ONLY[..], "a `task`"),
    };
    if text(args, "task").is_some() {
        sized(args)?;
    }
    let sized_here = |key: &str| text(args, "task").is_some() && SIZED.contains(&key);
    if let Some(stray) = only
        .iter()
        .find(|key| args.get(**key).is_some() && !sized_here(key))
    {
        return Err(Refused::Tool(format!(
            "`{stray}` is for reading {other}, so it goes with {other} id. Nothing was read."
        )));
    }
    match text(args, "task") {
        Some(said) => read_task(paths, args, said),
        None => papers::reading::read_doc(paths, args),
    }
}

// A task read is sized by `chars` and carried on by `cursor` only where it holds that much.
const SIZED: [&str; 2] = ["chars", "cursor"];

fn sized(args: &Value) -> Result<(), Refused> {
    let full = args.get("full").and_then(Value::as_bool).unwrap_or(false);
    let all = args.get("notes").and_then(Value::as_u64) == Some(0);
    if args.get("ref").is_some() {
        return Ok(());
    }
    if args.get("cursor").is_some() && !all {
        return Err(Refused::Tool(
            "`cursor` on a task carries on a `notes: 0` read in parts; its trail pages with \
             `view: \"trail\"`. Nothing was read."
                .into(),
        ));
    }
    if args.get("chars").is_some() && !full && !all {
        return Err(Refused::Tool(format!(
            "`chars` on a task sizes a `full: true` read or a `notes: 0` one, up to {}. Nothing \
             was read.",
            ASKED_AT_MOST
        )));
    }
    Ok(())
}

#[cfg(test)]
#[path = "looking_test.rs"]
mod tests;
