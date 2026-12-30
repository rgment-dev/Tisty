//! What a conversation is about, as the person is told it before it opens.

use serde::Serialize;
use tisty_core::State;
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;

use crate::plugin_bridge::cards::folder_reached;
use crate::plugin_bridge::{doc_named, doc_reached, task_within};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Doc,
    Task,
    Folder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct About {
    pub kind: Kind,
    pub title: String,
}

/// By its title, when the plugin may read it by itself. Any other is not there for it.
pub fn told(state: &State, record: &Installed, thing: &Thing) -> Result<About, Fault> {
    let (kind, title) = match thing {
        Thing::Task { task } => {
            let task = state.tasks.get(task);
            let task = task.filter(|one| task_within(record, one));
            (Kind::Task, task.map(|one| one.title.clone()))
        }
        Thing::Doc {
            doc,
            entry: None,
            version: None,
        } => {
            let kept = doc_named(state, doc.as_str());
            let kept = kept.filter(|one| doc_reached(state, record, one));
            (Kind::Doc, kept.map(|one| one.title.clone()))
        }
        Thing::Folder { folder } => {
            let one = state.folders.get(folder);
            let shown = |id| state.shows_folder(id) && folder_reached(state, record, id);
            let one = one.filter(|one| shown(one.id));
            (Kind::Folder, one.map(|one| one.name.clone()))
        }
        _ => return Err(Fault::invalid("of")),
    };
    let title = title.ok_or(Refused::Missing)?;
    Ok(About { kind, title })
}

#[cfg(test)]
#[path = "about_test.rs"]
mod tests;
