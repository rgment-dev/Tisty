use serde::{Deserialize, Serialize};

use crate::api::NEXT;

/// The folder a card or a tree is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stands {
    /// The one of the agents.
    Agents,
    /// Each of those the person has the plugin show.
    Chosen,
}

impl Stands {
    pub(crate) fn named(said: &str) -> Option<Self> {
        match said {
            "agents" => Some(Self::Agents),
            "chosen" if NEXT => Some(Self::Chosen),
            _ => None,
        }
    }
}
