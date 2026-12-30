//! Whether anything calls a hook of the person's still. Taking its approval back rests on this, so what is not known is
//! never taken for a no.

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::PathBuf;

use serde_json::Value;

use super::hook_clients::Wired;
use super::places::Place;
use super::{Stuck, files, found_hooks, hooks, json, user_hooks};

/// A file that calls it, and whether taking Tisty's entry out would leave it calling.
struct Calling {
    at: PathBuf,
    stays: bool,
}

/// The files that call it, however the call is written. None when an agent has no place here now, or a file of its
/// does not read.
pub fn calls(place: &Place, name: &str, asked: &[String]) -> Option<Vec<String>> {
    Some(told(calling(place, name, asked)?.iter()))
}

/// Those that would call it still once Tisty took its own entry out.
pub fn would_stay(place: &Place, name: &str, asked: &[String]) -> Option<Vec<String>> {
    let all = calling(place, name, asked)?;
    Some(told(all.iter().filter(|one| one.stays)))
}

fn told<'a>(all: impl Iterator<Item = &'a Calling>) -> Vec<String> {
    let apart: BTreeSet<String> = all.map(|one| one.at.display().to_string()).collect();
    apart.into_iter().collect()
}

fn calling(place: &Place, name: &str, asked: &[String]) -> Option<Vec<Calling>> {
    let mut all = Vec::new();
    for id in asked {
        let client = id.split_once('@').map_or(id.as_str(), |(one, _)| one);
        // Tisty never wrote in the files of one it does not know.
        let Some(kind) = hooks::kind(client) else {
            continue;
        };
        let (_, place) = super::agent_place_left(place, id)?;
        let own = kind.file(&place)?;
        let folder = own.parent()?;
        if let Err(why) = std::fs::read_dir(folder)
            && why.kind() != ErrorKind::NotFound
        {
            return None;
        }
        let theirs = found_hooks::files(kind, &place);
        for at in theirs
            .into_iter()
            .filter(|at| *at != own)
            .chain([own.clone()])
        {
            let text = files::text(&at).ok()?;
            if !says(&text, name)? {
                continue;
            }
            let left = || user_hooks::taken_away(kind, &text, name, files::before(&at).as_deref());
            let goes = at == own
                && super::writable(&place).is_ok()
                && left().is_some_and(|now| says(&now, name) == Some(false));
            all.push(Calling { at, stays: !goes });
        }
    }
    Some(all)
}

// None when it says something nobody can read: whatever is wrong in it may be put right.
fn says(text: &str, name: &str) -> Option<bool> {
    if text.trim().is_empty() {
        return Some(false);
    }
    json::value(text).map(|doc| within(&doc, name))
}

fn within(doc: &Value, name: &str) -> bool {
    match doc {
        Value::String(said) => runs(said, name),
        Value::Array(all) => {
            runs(&words(all.iter()), name) || all.iter().any(|one| within(one, name))
        }
        Value::Object(all) => {
            // Some agents keep the program in one key and what it is given in another.
            let lists = all.values().filter_map(Value::as_array).flatten();
            runs(&words(all.values().chain(lists)), name)
                || all.values().any(|one| within(one, name))
        }
        _ => false,
    }
}

fn words<'a>(all: impl Iterator<Item = &'a Value>) -> String {
    all.filter_map(Value::as_str).collect::<Vec<_>>().join(" ")
}

fn runs(said: &str, name: &str) -> bool {
    let apart = |one: char| one.is_whitespace() || "\"'`=;&|()".contains(one);
    let has = |word: &str| {
        said.split(apart)
            .any(|one| one.trim_matches(['\\', '^']) == word)
    };
    has("run-hook") && has(name)
}

/// What some files said, to leave them so again when a change to them stops half way.
pub struct Before(Vec<(PathBuf, String)>);

impl Before {
    pub fn of(all: impl IntoIterator<Item = PathBuf>) -> Result<Self, Stuck> {
        let apart: BTreeSet<PathBuf> = all.into_iter().collect();
        let read = |at: PathBuf| files::text(&at).map(|said| (at, said));
        apart
            .into_iter()
            .map(read)
            .collect::<Result<_, _>>()
            .map(Self)
    }

    pub fn again(self, place: &Place) {
        for (at, said) in self.0 {
            if let Ok(now) = files::text(&at) {
                let _ = files::Writes::default().change(&at, &now, &said, place.moved_aside(&at));
            }
        }
    }
}

#[cfg(test)]
#[path = "hook_calls_test.rs"]
mod tests;
