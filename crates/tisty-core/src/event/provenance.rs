use serde::{Deserialize, Serialize};
use serde_json::Value;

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

/// Where the words of a write came from, told by the Tisty that wrote them. What this one cannot read is never
/// taken for the person's hand.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Value", into = "Told")]
pub struct Provenance {
    pub way: Option<Way>,
    /// Written by a plugin that converses with an agent, so the words may be the agent's.
    pub talks: bool,
}

#[derive(Serialize)]
struct Told {
    #[serde(skip_serializing_if = "Option::is_none")]
    from: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    of: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    talks: bool,
}

const TYPED: &str = "typed";
const APPROVED: &str = "approved";
const SHEET: &str = "sheet";
const MIRROR: &str = "mirror";

impl Provenance {
    pub fn by(way: Way) -> Self {
        Self {
            way: Some(way),
            talks: false,
        }
    }

    pub fn talking(mut self, talks: bool) -> Self {
        self.talks |= talks;
        self
    }
}

impl From<Provenance> for Told {
    fn from(said: Provenance) -> Self {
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
        }
    }
}

// A known field that fails to parse refuses the whole store, so any shape a later build gives it is read.
impl From<Value> for Provenance {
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
        Self { way, talks }
    }
}

#[cfg(test)]
#[path = "provenance_test.rs"]
mod tests;
