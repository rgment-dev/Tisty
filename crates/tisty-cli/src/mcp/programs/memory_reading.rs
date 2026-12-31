use serde_json::{Value, json};
use tisty_core::Paths;
use tisty_core::api::mcp::agent_context::{self, About, Asking};
use tisty_core::model::TaskId;

use crate::mcp::kept::asked::text;
use crate::mcp::kept::hitching;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::mistaken::no_document_called;
use crate::mcp::kept::naming_tasks::gone;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::sights::in_sight;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::mirrored;

pub(in crate::mcp) fn read(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let one = |key: &String| matches!(key.as_str(), "task" | "doc" | "view");
    let mut keys = args.as_object().into_iter().flat_map(|all| all.keys());
    if let Some(stray) = keys.find(|key| !one(key)) {
        return Err(Refused::Tool(format!(
            "`view: \"memory\"` takes a `task` or a `doc` alone: send it without `{stray}`."
        )));
    }
    let (seen, _) = opened(paths)?;
    let (about, which, title) = match (text(args, "task"), text(args, "doc")) {
        (Some(said), _) => {
            let held = said.parse::<TaskId>().ok();
            let task = held
                .and_then(|id| seen.tasks.get(&id))
                .filter(|one| !one.put_away())
                .ok_or_else(|| gone(&seen, &said))?;
            (About::Task(task.id), said, task.title.clone())
        }
        (None, said) => {
            let said = said.unwrap_or_default();
            let Some(kept) = seen.docs.values().find(|one| one.file == said) else {
                return Err(Refused::Missing(no_document_called(&seen, &said)));
            };
            in_sight(&seen, kept, &said)?;
            let title = kept.title.clone().unwrap_or_else(|| said.clone());
            (About::Doc(kept.id), said, title)
        }
    };
    // What an agent may not see is already out of `seen`, and a link to it would then read as any other words.
    let whole = tisty_core::cache::project(&paths.store(), paths.cache()).map_err(hitch)?;
    let config = hitching::whole_here(paths)?;
    let zone = jiff::tz::TimeZone::system();
    let asking = Asking {
        paths,
        state: &whole,
        me: &config.device_id,
        zone: &zone,
    };
    let memory = agent_context::memory(&asking, about).map_err(|_| {
        Refused::Tool(format!(
            "Tisty hands over no memory of {title:?}. `workspace_read` without `view` brings what of it may be read."
        ))
    })?;
    let noted = memory.is_some();
    let told = memory.unwrap_or_else(|| {
        format!(
            "Nothing is noted on {title:?} yet. `workspace_read` without `view` brings its words."
        )
    });
    let key = match about {
        About::Task(_) => "task",
        About::Doc(_) => "doc",
    };
    // Some clients hand the model the structured answer alone, so the memory goes in it too.
    let shape = json!({ key: which, "noted": noted, "memory": told });
    Ok(mirrored(told, shape))
}
