//! The guards a tool call meets before any tool runs, in the order they are registered here:
//! each lets the call pass, answers it in the tool's stead, or refuses it. The order is part of
//! what they do, and each reads the store in its own way.

use serde_json::Value;
use tisty_core::Paths;

use crate::mcp::documents::guards::{asking, diary_left_alone, plugin_kinds};
use crate::mcp::kept::refused::Refused;
use crate::mcp::programs::agents_kept;

/// Lets the call pass with `None`, answers it with `Some`, or refuses it.
pub(in crate::mcp) type Guard = fn(&Paths, &str, &Value) -> Result<Option<Value>, Refused>;

/// Every guard, first to last: an ask is noted, AGENTS keeps its documents and folders, then the diary is left alone and a plugin's type keeps its documents.
pub(in crate::mcp) const GUARDS: &[(&str, Guard)] = &[
    ("asked", asking::asked),
    ("agents_kept", agents_kept::proposed_or_left),
    ("diary", diary_left_alone),
    ("plugin_kinds", plugin_kinds::kept_to_its_type),
];

/// The first guard that answers or refuses settles the call; past them all, the tool runs.
pub(in crate::mcp) fn ruled(
    paths: &Paths,
    name: &str,
    args: &Value,
) -> Result<Option<Value>, Refused> {
    for (_, guard) in GUARDS {
        if let Some(said) = guard(paths, name, args)? {
            return Ok(Some(said));
        }
    }
    Ok(None)
}

#[cfg(test)]
#[path = "guarding_test.rs"]
mod tests;
