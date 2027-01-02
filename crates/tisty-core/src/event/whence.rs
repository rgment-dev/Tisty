use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ulid::Ulid;

use super::{DeviceId, Op};

/// How the words of a write reached the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Way {
    /// By the person's hand, in the editor or the capture, over words the log already knew.
    Typed,
    /// Read by the person in a window of Tisty, and taken as theirs.
    Approved,
    /// In the sheet of this plugin, where Tisty cannot tell what the person typed.
    Sheet(String),
    /// From a file outside, through this mirror.
    Mirror(String),
}

/// Who wrote words that a yes of the person put in a document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Penned {
    pub by: DeviceId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
}

/// Whose words a write left, where they are not of whoever wrote it there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Worded {
    By(Penned),
    /// A file outside Tisty said them.
    Outside,
}

/// Where the words of a write came from, told by the Tisty that wrote them. What this one cannot read is never
/// taken for the person's hand.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Value", into = "Told")]
pub struct Whence {
    pub way: Option<Way>,
    /// Written by a plugin that converses with an agent, so the words may be the agent's.
    pub talks: bool,
    /// Whose the words are, where the way they came does not say it.
    pub worded: Option<Worded>,
}

/// Which of the words being written were an agent's before Tisty took them there, whoever's hand does it now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Telling {
    #[default]
    None,
    /// The ones kept under these ids, as `Op::words` gives them.
    These(BTreeSet<Ulid>),
    All,
}

impl Telling {
    pub fn and(self, more: Self) -> Self {
        match (self, more) {
            (Self::All, _) | (_, Self::All) => Self::All,
            (Self::None, one) | (one, Self::None) => one,
            (Self::These(mut one), Self::These(other)) => {
                one.extend(other);
                Self::These(one)
            }
        }
    }

    pub(crate) fn of(&self, op: &Op) -> bool {
        op.words().is_some_and(|words| match self {
            Self::None => false,
            Self::These(ids) => ids.contains(&words),
            Self::All => true,
        })
    }
}

#[derive(Serialize)]
struct Told {
    #[serde(skip_serializing_if = "Option::is_none")]
    from: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    of: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    talks: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    worded: Option<Worded>,
}

const TYPED: &str = "typed";
const APPROVED: &str = "approved";
const SHEET: &str = "sheet";
const MIRROR: &str = "mirror";

impl Whence {
    pub fn by(way: Way) -> Self {
        Self {
            way: Some(way),
            ..Self::default()
        }
    }

    /// Taken by the person just as `by` wrote them.
    pub fn penned(mut self, by: &DeviceId, via: Option<&str>) -> Self {
        self.worded = Some(Worded::By(Penned {
            by: by.clone(),
            via: via.map(str::to_owned),
        }));
        self
    }

    /// Taken as a file outside Tisty said them.
    pub fn outside(mut self) -> Self {
        self.worded = Some(Worded::Outside);
        self
    }

    pub(crate) fn worded(&self) -> Option<Worded> {
        match (&self.worded, &self.way) {
            (Some(worded), _) => Some(worded.clone()),
            (None, Some(Way::Mirror(_))) => Some(Worded::Outside),
            _ => None,
        }
    }

    pub fn talking(mut self, talks: bool) -> Self {
        self.talks |= talks;
        self
    }
}

impl From<Whence> for Told {
    fn from(said: Whence) -> Self {
        let (from, of) = match said.way {
            None => (None, None),
            Some(Way::Typed) => (Some(TYPED), None),
            Some(Way::Approved) => (Some(APPROVED), None),
            Some(Way::Sheet(plugin)) => (Some(SHEET), Some(plugin)),
            Some(Way::Mirror(mirror)) => (Some(MIRROR), Some(mirror)),
        };
        Self {
            from,
            of,
            talks: said.talks,
            worded: said.worded,
        }
    }
}

// A known field that fails to parse refuses the whole store, so any shape a later build gives it is read.
impl From<Value> for Whence {
    fn from(said: Value) -> Self {
        let word = |key: &str| said.get(key).and_then(Value::as_str);
        let of = || word("of").map(str::to_owned);
        let way = match word("from") {
            Some(TYPED) => Some(Way::Typed),
            Some(APPROVED) => Some(Way::Approved),
            Some(SHEET) => of().map(Way::Sheet),
            Some(MIRROR) => of().map(Way::Mirror),
            _ => None,
        };
        let talks = said
            .get("talks")
            .is_some_and(|talks| *talks != Value::Bool(false));
        let worded = said
            .get("worded")
            .and_then(|one| Worded::deserialize(one).ok());
        Self { way, talks, worded }
    }
}

#[cfg(test)]
#[path = "whence_test.rs"]
mod tests;
