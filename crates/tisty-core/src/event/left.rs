use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Thing;

/// What an agent leaves the next one about a document or a task: where to go on from, and what it summed up on compacting.
/// The person never reads it. Each half is said apart, so two computers that say different ones keep both.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "Value")]
pub struct AgentLeft {
    pub of: Thing,
    /// Null lets go of what was said before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_here: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compacted: Option<Option<String>>,
}

// Read as said and never refused: a known operation that fails to parse refuses the whole store.
impl From<Value> for AgentLeft {
    fn from(said: Value) -> Self {
        let half = |name: &str| match said.get(name)? {
            Value::Null => Some(None),
            Value::String(words) => Some(Some(words.clone())),
            _ => None,
        };
        let of = said.get("of").and_then(Value::as_str).unwrap_or_default();
        Self {
            of: Thing::from(of.to_owned()),
            start_here: half("start_here"),
            compacted: half("compacted"),
        }
    }
}
