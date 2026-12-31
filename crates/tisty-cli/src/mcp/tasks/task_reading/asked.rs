use serde_json::Value;

use super::{ASKED_AT_MOST, NOTES_WHOLE_UP_TO};
use crate::mcp::kept::refused::Refused;

/// What a read asked of the notes: the latest by count, or all of them within a budget, from the
/// oldest on when it asks for them in parts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::mcp) enum Asked {
    Latest(u64),
    All { at_most: usize, from: Option<usize> },
}

/// The budget of a task read: `chars` when it asks one, up to `ASKED_AT_MOST`.
pub(in crate::mcp) fn budget(args: &Value) -> usize {
    args.get("chars")
        .and_then(Value::as_u64)
        .map_or(NOTES_WHOLE_UP_TO, |asked| {
            (asked as usize).min(ASKED_AT_MOST)
        })
}

pub(in crate::mcp) fn widened(args: &Value) -> Result<Option<Asked>, Refused> {
    match args.get("notes") {
        None | Some(Value::Null) => Ok(None),
        Some(said) => match said.as_u64() {
            Some(0) => {
                let paged = args.get("chars").is_some() || args.get("cursor").is_some();
                let from = args.get("cursor").and_then(Value::as_u64).unwrap_or(0) as usize;
                Ok(Some(Asked::All {
                    at_most: budget(args),
                    from: paged.then_some(from),
                }))
            }
            Some(latest) => Ok(Some(Asked::Latest(latest))),
            None => Err(Refused::Tool(format!(
                "`notes` is how many of the latest journal notes to bring, or 0 for all of them, \
                 not {said}."
            ))),
        },
    }
}
