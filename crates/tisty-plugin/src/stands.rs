use serde::{Deserialize, Serialize};

/// The folder a card or a tree is of, or the type of document a card is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stands {
    /// The one of the agents.
    Agents,
    /// Each of those the person has the plugin show.
    Chosen,
    /// No folder: the documents of a type, wherever they are. No tree is of one.
    Type,
}

impl Stands {
    pub(crate) fn named(said: &str) -> Option<Self> {
        match said {
            "agents" => Some(Self::Agents),
            "chosen" => Some(Self::Chosen),
            "type" => Some(Self::Type),
            _ => None,
        }
    }
}
