use serde_json::{Value, json};
use tisty_core::State;
use tisty_core::api::mcp::agent;
use tisty_core::api::tasks::standing::Standing;
use tisty_core::model::{Priority, Tag, Task};

use crate::mcp::kept::naming_tasks::list_of;
use crate::mcp::kept::shown::when;

/// A field that says nothing still costs the reader a line, so it is left out.
pub(in crate::mcp) fn brief(task: &Task, state: &State, today: jiff::civil::Date) -> Value {
    let mut kept = serde_json::Map::new();
    let mut put = |key: &str, one: Value| {
        let empty = one.is_null()
            || one.as_str() == Some("")
            || one.as_array().is_some_and(|all| all.is_empty());
        if !empty {
            kept.insert(key.into(), one);
        }
    };
    put("id", json!(task.id.to_string()));
    put("title", json!(task.title));
    put("status", json!(task.status));
    put(
        "closed",
        json!(task.completed_at.filter(|_| !task.is_open()).map(when)),
    );
    put(
        "date",
        json!(task.date.as_ref().map(|d| d.date().to_string())),
    );
    put(
        "deadline",
        json!(task.deadline.as_ref().map(|d| d.date().to_string())),
    );
    put("standing", json!(standing_of(task, today)));
    put(
        "reminders",
        json!(
            task.reminders
                .iter()
                .map(|one| one.at.to_string())
                .collect::<Vec<_>>()
        ),
    );
    put(
        "tags",
        json!(task.tags.iter().map(Tag::as_str).collect::<Vec<_>>()),
    );
    put("source", json!(task.source));
    // Where it ended up and how the person ranked it: reading them is how an agent sees a
    // decision it cannot make itself.
    put("list", json!(list_of(state, task)));
    put(
        "priority",
        json!((task.priority != Priority::Unset).then_some(task.priority)),
    );
    let by_agent = task
        .created_by
        .as_ref()
        .is_some_and(|who| state.assistants.contains(who));
    put("by_agent", json!(by_agent));
    put(
        "for",
        json!(match (by_agent, state.agents_own(task)) {
            (false, _) => None,
            (true, true) => Some("agent"),
            (true, false) => Some("person"),
        }),
    );
    put(
        "via",
        json!(
            task.created_via
                .as_deref()
                .filter(|via| by_agent || agent::from_a_plugin(via))
                .map(agent::client_named)
        ),
    );
    put(
        "said_done",
        json!(
            task.resolved
                .as_ref()
                .filter(|one| !one.drop)
                .map(|one| when(one.at))
        ),
    );
    put(
        "said_not_doing",
        json!(
            task.resolved
                .as_ref()
                .filter(|one| one.drop)
                .map(|one| when(one.at))
        ),
    );
    put(
        "reopen_asked",
        json!(task.reopen_asked.as_ref().map(|one| when(one.at))),
    );
    put(
        "part_of",
        json!(task.part_of.map(|whole| whole.to_string())),
    );
    let (closed, all) = state
        .parts_of(task.id)
        .filter(|part| !part.folded())
        .fold((0, 0), |(closed, all), part| {
            (closed + usize::from(!part.is_open()), all + 1)
        });
    if all > 0 {
        put("parts", json!(format!("{closed}/{all}")));
    }
    Value::Object(kept)
}

/// A closed task's dates no longer press, so it is never handed a standing that would read as urgent.
pub(in crate::mcp) fn standing_of(task: &Task, today: jiff::civil::Date) -> Option<Standing> {
    let how = tisty_core::api::tasks::standing::standing(task, today);
    (task.is_open() && how != Standing::Undated).then_some(how)
}
