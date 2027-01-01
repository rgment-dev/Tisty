//! What something of a plugin hangs from, as the plugin names it and as the log does.

use serde_json::json as said;
use tisty_core::event;
use tisty_core::state::State;
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;

use crate::plugin_bridge::cards;
use crate::plugins::door::reach::{doc_reached, task_within};
use crate::plugins::kept::found::doc_named;

/// What it would hang from, as the log names it. Out of the plugin's reach it is as if it were not there.
pub fn hung(state: &State, record: &Installed, of: &Thing) -> Result<event::Thing, Fault> {
    let missing = || Fault::from(Refused::Missing);
    match of {
        Thing::Task { task } => state
            .tasks
            .get(&task.0)
            .filter(|task| task_within(record, task))
            .map(|task| event::Thing::Task(task.id))
            .ok_or_else(missing),
        Thing::Doc {
            doc,
            entry,
            version: None,
        } => {
            let kept = doc_named(state, doc.as_str())
                .filter(|kept| doc_reached(state, record, kept))
                .ok_or_else(missing)?;
            Ok(match entry {
                Some(entry) => event::Thing::Entry(kept.id, entry.as_str().to_owned()),
                None => event::Thing::Doc(kept.id),
            })
        }
        Thing::Folder { folder } => Some(folder.0)
            .filter(|id| {
                state.folders.contains_key(id) && cards::folder_reached(state, record, *id)
            })
            .map(event::Thing::Folder)
            .ok_or_else(missing),
        _ => Err(Fault::invalid("of")),
    }
}

/// The same thing as a plugin names it, or nothing when it is out of its reach by now.
pub fn told(state: &State, record: &Installed, of: &event::Thing) -> Option<Thing> {
    let named = match of {
        event::Thing::Task(id) => said!({ "task": id }),
        event::Thing::Folder(id) => said!({ "folder": id }),
        event::Thing::Doc(id) => said!({ "doc": state.docs.get(id)?.file }),
        event::Thing::Entry(id, entry) => {
            said!({ "doc": state.docs.get(id)?.file, "entry": entry })
        }
        event::Thing::Unknown(_) => return None,
    };
    let named = serde_json::from_value(named).ok()?;
    hung(state, record, &named).ok().map(|_| named)
}
