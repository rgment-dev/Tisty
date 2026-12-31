use serde_json::{Value, json};

use super::replacing::over_again;
use crate::mcp::kept::doc_names::page_task;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::page_notes;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::told;
use tisty_core::Paths;
use tisty_core::api::documents::attach;
use tisty_core::api::documents::docs;

pub(super) fn notes_put_back(
    paths: &Paths,
    which: &str,
    slot: &docs::NotesBefore,
    now: &str,
    body: &str,
) -> Result<Value, Refused> {
    let (state, mut store) = opened(paths)?;
    let task = page_task(&state, which)
        .map_or_else(|| format!("[{which}]"), |one| format!("{:?}", one.title));
    let print = attach::printed(now.as_bytes());
    let said = over_again(
        paths,
        &json!({ "print": print }),
        &state,
        &mut store,
        which,
        body,
    )?;
    let back = docs::NotesBefore {
        before: slot.after.clone(),
        after: slot.before.clone(),
        undone: !slot.undone,
    };
    docs::keep_notes_before(paths.data(), which, &back).map_err(hitch)?;
    page_notes::left_as_assistants(paths, which, now, body);
    let mut kept = said["structuredContent"].clone();
    kept["notes_put_back"] = json!(true);
    Ok(told(
        format!(
            "Swapped the assistant's notes on {task}'s page back to what the digest wrote over; \
             the notes added after it, its steps, ticks and the person's words stay as they are. \
             Calling this again swaps the digest back in."
        ),
        kept,
    ))
}
