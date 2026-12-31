use serde_json::Value;
use tisty_core::Paths;

use crate::mcp::documents::diary;
use crate::mcp::kept::out_of_bounds;
use crate::mcp::kept::refused::Refused;

pub(in crate::mcp) mod asking;
pub(in crate::mcp) mod kinds;
pub(in crate::mcp) mod plugin_kinds;

/// Refuses a write that adds the line that marks a type of document, or that adds or changes the one that makes it an assistant's.
pub(in crate::mcp) fn body_kept(paths: &Paths, before: &str, after: &str) -> Result<(), Refused> {
    kinds::marker_kept(before, after)?;
    plugin_kinds::marker_kept(paths, before, after)?;
    out_of_bounds::agent_line_kept(before, after)
}

pub(in crate::mcp) fn diary_left_alone(
    paths: &Paths,
    name: &str,
    args: &Value,
) -> Result<Option<Value>, Refused> {
    diary::left_alone(paths, name, args).map(|()| None)
}
