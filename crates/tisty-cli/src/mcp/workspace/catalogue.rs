mod effects;
mod rules;
mod sections;
mod sizes;
mod taught;

use serde_json::Value;

#[cfg(test)]
pub(in crate::mcp) use effects::ONLY_READS;
pub(in crate::mcp) use effects::{EFFECTS, Effect, only_reads};
pub(crate) use effects::{is_tool, known, writes};
pub(in crate::mcp) use rules::{SECTIONED_PAST, rules};
pub(in crate::mcp) use sizes::{counted, size, weight};
#[cfg(test)]
use taught::TAUGHT;
pub(in crate::mcp) use taught::instructions;

pub(in crate::mcp) fn tools() -> Value {
    super::super::tool_list::tools()
}

#[cfg(test)]
#[path = "catalogue_test.rs"]
mod tests;
