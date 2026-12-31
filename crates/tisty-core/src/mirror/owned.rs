//! What a union takes: a document, or a value a plugin keeps for itself, which only goes out.

use serde_json::Value;

use super::union::{LOOSE, named};
use crate::event::{DeviceId, Whose};
use crate::model::DocId;

// No id of a document has a colon.
const OWN: &str = "own:";

/// What a file is kept for.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Of {
    Doc(DocId),
    /// A key of a plugin's, whose it is with it: two plugins may use the same one.
    Own {
        of: String,
        key: String,
    },
}

impl Of {
    pub fn own(whose: &Whose, key: &str) -> Self {
        Self::Own {
            of: named(whose, ""),
            key: key.to_owned(),
        }
    }

    pub fn doc(&self) -> Option<DocId> {
        match self {
            Self::Doc(id) => Some(*id),
            Self::Own { .. } => None,
        }
    }

    /// The key that says so in the book, whoever's it is.
    pub fn key_of(said: &str) -> Option<&str> {
        let whose = said.strip_prefix(OWN)?;
        let whose = whose.strip_prefix(LOOSE).unwrap_or(whose);
        whose.split_once('/').map(|(_, key)| key)
    }

    /// The same, when it is of this plugin.
    pub fn key_in<'a>(said: &'a str, whose: &Whose) -> Option<&'a str> {
        said.strip_prefix(OWN)?.strip_prefix(&named(whose, ""))
    }
}

impl std::fmt::Display for Of {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Doc(id) => write!(f, "{id}"),
            Self::Own { of, key } => write!(f, "{OWN}{of}{key}"),
        }
    }
}

impl From<DocId> for Of {
    fn from(id: DocId) -> Self {
        Self::Doc(id)
    }
}

impl PartialEq<DocId> for Of {
    fn eq(&self, id: &DocId) -> bool {
        matches!(self, Self::Doc(one) if one == id)
    }
}

/// A value as the plugin left it.
#[derive(Debug, Clone, PartialEq)]
pub struct Owned {
    pub value: Value,
    /// Which computer wrote it, or `None` for one that never left this one.
    pub by: Option<DeviceId>,
}

impl Owned {
    /// Words go as they are; anything else, as JSON says it.
    pub(super) fn words(&self) -> String {
        match &self.value {
            Value::String(words) => words.clone(),
            other => format!("{other:#}\n"),
        }
    }
}
