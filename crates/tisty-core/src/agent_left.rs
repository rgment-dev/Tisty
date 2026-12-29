//! What agents leave one another about a document or a task. It travels in the log to the person's other computers, and it
//! is kept apart from the task, the document and its words, so nothing that shares or exports those takes it along.

use std::collections::BTreeMap;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use ulid::Ulid;

use crate::event::{AgentLeft, DeviceId, Event, Thing};
use crate::state::State;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Words {
    pub text: String,
    pub at: Timestamp,
    pub by: DeviceId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Left {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_here: Option<Words>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compacted: Option<Words>,
}

pub type AllLeft = BTreeMap<Ulid, Left>;

pub(crate) fn about(of: &Thing) -> Option<Ulid> {
    match of {
        Thing::Task(id) | Thing::Doc(id) => Some(*id),
        Thing::Entry(..) | Thing::Folder(_) | Thing::Unknown(_) => None,
    }
}

impl State {
    pub(crate) fn agent_left_said(&mut self, event: &Event, d: &AgentLeft) {
        let Some(id) = about(&d.of).filter(|id| !self.is_erased(*id)) else {
            return;
        };
        let words = |said: &Option<String>| {
            let text = said.as_deref().map(str::trim).filter(|one| !one.is_empty());
            text.map(|text| Words {
                text: text.to_owned(),
                at: event.timestamp,
                by: event.device.clone(),
                via: event.via.clone(),
            })
        };
        let left = self.agent_left.entry(id).or_default();
        if let Some(said) = &d.start_here {
            left.start_here = words(said);
        }
        if let Some(said) = &d.compacted {
            left.compacted = words(said);
        }
        if *left == Left::default() {
            self.agent_left.remove(&id);
        }
    }
}

#[cfg(test)]
#[path = "agent_left_test.rs"]
mod tests;
