//! The place of a file inside its folder, from a pattern and the parts a document gave it.

use std::collections::BTreeMap;
use std::path::PathBuf;

const LONGEST_NAME: usize = 240;
const LONGEST: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Astray {
    /// The pattern asks for a part nobody gave.
    Without(String),
    Pattern,
    /// A step of the way that a system would refuse, read as another or take somewhere else.
    Step(String),
}

enum Piece<'a> {
    Words(&'a str),
    Part { name: &'a str, several: bool },
}

fn pieces(pattern: &str) -> Result<Vec<Piece<'_>>, Astray> {
    let mut all = Vec::new();
    let mut rest = pattern;
    while let Some(at) = rest.find(['{', '}']) {
        all.push(Piece::Words(&rest[..at]));
        let mark = &rest[at..at + 1];
        rest = &rest[at + 1..];
        if let Some(after) = rest.strip_prefix(mark) {
            all.push(Piece::Words(mark));
            rest = after;
            continue;
        }
        let (named, after) = match mark {
            "{" => rest.split_once('}').ok_or(Astray::Pattern)?,
            _ => return Err(Astray::Pattern),
        };
        let (name, several) = match named.strip_suffix("...") {
            Some(name) => (name, true),
            None => (named, false),
        };
        all.push(Piece::Part { name, several });
        rest = after;
    }
    all.push(Piece::Words(rest));
    Ok(all)
}

/// The parts a pattern asks for.
pub(super) fn asked(pattern: &str) -> Result<Vec<String>, Astray> {
    let names = pieces(pattern)?.into_iter().filter_map(|one| match one {
        Piece::Part { name, .. } => Some(name.to_owned()),
        Piece::Words(_) => None,
    });
    Ok(names.collect())
}

/// `{name}` is one step or a piece of one, `{name...}` may be several, and `{{` and `}}` are the marks themselves.
pub fn laid(pattern: &str, parts: &BTreeMap<String, String>) -> Result<PathBuf, Astray> {
    let mut whole = String::new();
    for one in pieces(pattern)? {
        match one {
            Piece::Words(words) => whole.push_str(words),
            Piece::Part { name, several } => {
                let value = parts
                    .get(name)
                    .ok_or_else(|| Astray::Without(name.to_string()))?;
                if value.is_empty() || (!several && value.contains('/')) {
                    return Err(Astray::Step(value.clone()));
                }
                whole.push_str(value);
            }
        }
    }
    if whole.len() > LONGEST {
        return Err(Astray::Pattern);
    }
    literal(&whole)
}

/// The same with nothing to fill in.
pub(super) fn literal(whole: &str) -> Result<PathBuf, Astray> {
    match whole.split('/').find(|step| !sound(step)) {
        Some(step) => Err(Astray::Step(step.to_string())),
        None => Ok(whole.split('/').collect()),
    }
}

// The same on every system: a store travels, and a name good only here would be another file there.
fn sound(step: &str) -> bool {
    !step.is_empty()
        && step.len() <= LONGEST_NAME
        && !step.starts_with(' ')
        && !step.ends_with(['.', ' '])
        && !step
            .chars()
            .any(|one| "\\:*?\"<>|".contains(one) || one.is_control())
        && !step.chars().any(crate::agents::disguises)
        && !crate::attach::reserved(step)
        && !a_device(step)
        && !shortened(step)
}

// Windows takes these for a device too, and `reserved` knows only the plain ones.
fn a_device(step: &str) -> bool {
    let stem = step.split('.').next().unwrap_or(step).trim_end();
    let stem = stem.to_ascii_uppercase();
    let port = ["COM", "LPT"].iter().find_map(|one| stem.strip_prefix(one));
    port.is_some_and(|n| matches!(n, "¹" | "²" | "³")) || matches!(&*stem, "CONIN$" | "CONOUT$")
}

// `PROGRA~1` is another name Windows gives a folder that has its own.
fn shortened(step: &str) -> bool {
    let stem = step.split('.').next().unwrap_or(step);
    stem.len() <= 8
        && stem.rsplit_once('~').is_some_and(|(named, turn)| {
            !named.is_empty() && !turn.is_empty() && turn.bytes().all(|one| one.is_ascii_digit())
        })
}

#[cfg(test)]
#[path = "route_test.rs"]
mod tests;
