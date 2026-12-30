//! The names that connect a program to an agent over MCP. No permission opens them, so no piece is put under one nor
//! holds one. What the person has of it in the same file is theirs and stops nothing, but for who keeps the whole file.

use std::path::Path;

use super::json;
use super::tree::{Kids, Node};

/// What people read, where the name of it connects nothing.
const PROSE: [&str; 8] = ["md", "markdown", "mdc", "txt", "csv", "html", "htm", "ics"];
const SETTINGS: [&str; 7] = [
    "json",
    "jsonc",
    "json5",
    "code-workspace",
    "toml",
    "yaml",
    "yml",
];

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

/// Whether a whole file is one of them by its name, or by a folder on its way from `root`.
pub fn named(root: &Path, at: &Path) -> bool {
    let inside = at.strip_prefix(root).unwrap_or(at);
    let mut steps = root.file_name().into_iter().chain(inside.iter());
    !ends_in(at, &PROSE) && steps.any(|one| names_it(&one.to_string_lossy()))
}

/// Whether what a whole file says connects one, whatever it is called.
pub fn said(at: &Path, file: &[u8]) -> bool {
    let Some(text) = std::str::from_utf8(file)
        .ok()
        .filter(|_| !ends_in(at, &PROSE))
    else {
        return false;
    };
    let text = text.trim_start_matches(super::BOM);
    if let Some(node) = json::read(text) {
        return within(&node);
    }
    if let Ok(table) = text.parse::<toml::Table>() {
        return in_table(&table);
    }
    // Nobody here reads it whole, and the program it is for may.
    let mut words = text.split(|one: char| !(one.is_alphanumeric() || "_-".contains(one)));
    ends_in(at, &SETTINGS) && (words.any(connects) || escapes(text))
}

fn ends_in(at: &Path, all: &[&str]) -> bool {
    let ending = at.extension().and_then(|one| one.to_str());
    ending.is_some_and(|one| all.contains(&one.to_ascii_lowercase().as_str()))
}

fn in_table(table: &toml::Table) -> bool {
    table
        .iter()
        .any(|(name, held)| connects(name) || held_in(held))
}

fn held_in(held: &toml::Value) -> bool {
    match held {
        toml::Value::Table(table) => in_table(table),
        toml::Value::Array(all) => all.iter().any(held_in),
        _ => false,
    }
}

// A letter written by its number, which could be one of the name.
fn escapes(text: &str) -> bool {
    text.split('\\').skip(1).any(|after| {
        let mut all = after.chars();
        let long = match all.next() {
            Some('x') => 2,
            Some('u') => 4,
            Some('U') => 8,
            _ => return false,
        };
        all.take(long).filter(char::is_ascii_hexdigit).count() == long
    })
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
