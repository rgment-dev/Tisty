//! The names that connect a program to an agent over MCP. No permission opens them, so no piece is put under one nor
//! holds one. What the person has of it in the same file is theirs and stops nothing.

use std::path::Path;

use super::tree::{Kids, Node};

const KNOWN: [&str; 6] = [
    "context_server",
    "context-server",
    "contextserver",
    "contextprotocol",
    "context_protocol",
    "context-protocol",
];

/// Whether the file, or a name on the way to the piece, is one of them.
pub fn on_the_way(file: &Path, steps: &[String]) -> bool {
    let name = file.file_name().map(|one| one.to_string_lossy());
    name.is_none_or(|one| names_it(&one)) || steps.iter().any(|one| connects(one))
}

pub fn within(node: &Node) -> bool {
    match &node.kids {
        Kids::Object(all) => all
            .iter()
            .any(|one| connects(&one.name) || within(&one.node)),
        Kids::List(all) => all.iter().any(within),
        Kids::None => false,
    }
}

fn connects(name: &str) -> bool {
    // The moments of a call, as `beforeMCPExecution`, only listen.
    names_it(name) && !name.to_ascii_lowercase().ends_with("execution")
}

fn names_it(said: &str) -> bool {
    let low = said.to_ascii_lowercase();
    // `streamCpu` holds the three letters and is no name of it.
    let named = low
        .match_indices("mcp")
        .any(|(at, _)| &said[at..at + 3] != "mCp" || low[at + 3..].contains("server"));
    named || KNOWN.iter().any(|one| low.contains(one))
}
