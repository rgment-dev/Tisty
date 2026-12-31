use serde_json::{Value, json};
use tisty_core::State;
use tisty_core::api::documents::attach;
use tisty_core::api::tasks::task_docs;
use tisty_core::model::Task;

use crate::mcp::kept::asked::text;
use crate::mcp::kept::each;
use crate::mcp::kept::naming_tasks::named_task;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::shown::when;
use crate::mcp::kept::telling::{mirrored, told};

pub(super) fn answered(
    state: &State,
    task: &Task,
    args: &Value,
    plainly: String,
    mut whole: Value,
) -> Result<Value, Refused> {
    each::said_once(&mut whole, &["journal", "parts"]);
    let print = answer_print(&plainly, &whole, &unseen(state, task));
    if let Some(since) = text(args, "print").and_then(|held| held_since(&held, &print)) {
        return Ok(told(
            format!(
                "Nothing on {} changed since you read it{since}: what you hold still stands. \
                 Without `print`, `workspace_read` brings it whole again.",
                named_task(state, task)
            ),
            json!({ "id": task.id.to_string(), "status": task.status, "unchanged": true, "print": text(args, "print") }),
        ));
    }
    whole["print"] = json!(format!("{print}.{}", jiff::Timestamp::now().as_second()));
    Ok(mirrored(plainly, whole))
}

fn answer_print(plainly: &str, whole: &Value, unseen: &str) -> String {
    let shown = format!("{plainly}\n{whole}\n{unseen}");
    attach::printed(shown.as_bytes())[..PRINT_HELD].to_string()
}

// An index cuts steps and never shows a step's page, yet either moving must move the print.
fn unseen(state: &State, task: &Task) -> String {
    let owner = task_docs::owner(state, task.id);
    let parts: Vec<&Task> = state.parts_of(task.id).collect();
    let mut pages: Vec<&tisty_core::model::Kept> = state
        .docs
        .values()
        .filter(|one| {
            state
                .of_a_task(one)
                .is_some_and(|of| of == task.id || of == owner)
        })
        .collect();
    pages.sort_by_key(|one| one.id);
    serde_json::to_string(&(task, parts, pages)).unwrap_or_default()
}

// The print carries the second it was read at, so «unchanged since» needs no memory of the call.
fn held_since(held: &str, print: &str) -> Option<String> {
    let (said, at) = held.split_once('.').unwrap_or((held, ""));
    if said != print {
        return None;
    }
    let since = at
        .parse::<i64>()
        .ok()
        .and_then(|second| jiff::Timestamp::from_second(second).ok())
        .map(|at| format!(", {}", when(at)))
        .unwrap_or_default();
    Some(since)
}

const PRINT_HELD: usize = 16;
