use serde_json::Value;

use super::super::brain;

/// What a call does to what the person keeps, which hosts read to decide what to ask about first.
#[derive(Clone, Copy)]
pub(in crate::mcp) enum Effect {
    Reads,
    // Changes nothing the person keeps, but the next call hears only what moved after this one.
    Looks,
    Adds,
    Sets,
    Replaces,
    Rewrites,
    // Rewrites, and reads and writes files on this computer outside the store (Downloads, Documents,
    // Pictures, Desktop, temp): an open world.
    Reaches,
}

// The hints each kind must say, which the literals in `tool_list` are held to.
#[cfg(test)]
impl Effect {
    pub(super) fn annotations(self) -> Value {
        let reads = matches!(self, Effect::Reads | Effect::Looks);
        let overwrites = matches!(self, Effect::Replaces | Effect::Rewrites | Effect::Reaches);
        let again = matches!(self, Effect::Reads | Effect::Sets | Effect::Replaces);
        serde_json::json!({
            "readOnlyHint": reads,
            "destructiveHint": overwrites,
            "idempotentHint": again,
            "openWorldHint": matches!(self, Effect::Reaches),
        })
    }
}

pub(in crate::mcp) const EFFECTS: [(&str, Effect); 15] = [
    ("workspace_resume", Effect::Looks),
    ("workspace_search", Effect::Reads),
    ("workspace_read", Effect::Reads),
    ("workspace_help", Effect::Reads),
    ("task_create", Effect::Adds),
    ("task_update", Effect::Replaces),
    ("task_edit_steps", Effect::Rewrites),
    ("task_note", Effect::Rewrites),
    ("task_resolve", Effect::Sets),
    ("doc_create", Effect::Adds),
    ("doc_edit", Effect::Rewrites),
    ("doc_edit_table", Effect::Rewrites),
    ("doc_organize", Effect::Sets),
    ("doc_annotate", Effect::Sets),
    ("file_transfer", Effect::Reaches),
];

pub(crate) fn is_tool(name: &str) -> bool {
    known(name).is_some()
}

pub(crate) fn known(name: &str) -> Option<&'static str> {
    EFFECTS
        .iter()
        .find(|(named, _)| *named == name)
        .map(|(named, _)| *named)
}

pub(crate) fn writes(name: &str) -> bool {
    match EFFECTS.iter().find(|(named, _)| *named == name) {
        Some((_, effect)) => !matches!(effect, Effect::Reads | Effect::Looks),
        // A retired name is answered with the new one, and nothing is done.
        None => brain::moved(name).is_none(),
    }
}

// A tool missing here only rings for nothing; the window's own round still catches what it wrote.
pub(in crate::mcp) const ONLY_READS: [&str; 4] = [
    "workspace_resume",
    "workspace_search",
    "workspace_read",
    "workspace_help",
];

pub(in crate::mcp) fn only_reads(name: &str, params: &Value) -> bool {
    ONLY_READS.contains(&name)
        || (name == "file_transfer" && params["arguments"]["action"].as_str() == Some("export_doc"))
}
