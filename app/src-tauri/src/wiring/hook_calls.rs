//! Whether anything calls a hook of the person's still. Taking its approval back rests on this, so what is not known is
//! never taken for a no.

use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_json::Value;
use tisty_core::api::syncing::linked::same_file;

use super::hook_clients::Wired;
use super::places::Place;
use super::{Stuck, files, found_hooks, hooks, json, user_hooks};
use crate::answers::agents_chosen::as_led;

/// A file that calls it, with each command that does, as it is written there.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Calls {
    pub at: String,
    pub commands: Vec<String>,
}

/// The files that call it, however the call is written. None when an agent has no place here now, or a file of its
/// does not read.
pub fn calls(place: &Place, name: &str, asked: &[String]) -> Option<Vec<Calls>> {
    let all = calling(place, name, asked)?;
    Some(all.into_iter().map(|(one, _)| one).collect())
}

/// Those that would call it still once Tisty took its own entry out.
pub fn would_stay(place: &Place, name: &str, asked: &[String]) -> Option<Vec<String>> {
    let all = calling(place, name, asked)?;
    let stay = all.into_iter().filter(|(_, goes)| !goes);
    Some(stay.map(|(one, _)| one.at).collect())
}

/// Whether the entries Tisty writes for the hooks of one of those assistants go in that file.
pub fn goes_in(place: &Place, asked: &[&str], at: &Path) -> bool {
    let at = as_led(at);
    asked.iter().any(|id| {
        let own = super::agent_place_left(place, id)
            .and_then(|(client, place)| hooks::kind(&client)?.file(&place));
        own.is_some_and(|own| same_file(&as_led(&own), &at))
    })
}

/// Whether a file calls that hook, or None when it does not read.
pub fn called_in(text: &str, name: &str) -> Option<bool> {
    commands_of(text, name).map(|all| !all.is_empty())
}

/// What a file says without Tisty's entry for that hook. None when it would be called still, or the person turned the
/// entry off there.
pub fn without(kind: hooks::Kind, at: &Path, text: &str, name: &str) -> Option<String> {
    if user_hooks::off_by_hand(kind, text, name) {
        return None;
    }
    let now = user_hooks::taken_away(kind, text, name, files::before(at).as_deref())?;
    commands_of(&now, name)?.is_empty().then_some(now)
}

// Each file once, and whether taking Tisty's entry out leaves nothing in it that calls.
fn calling(place: &Place, name: &str, asked: &[String]) -> Option<Vec<(Calls, bool)>> {
    let mut all = BTreeMap::new();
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
            let commands = commands_of(&text, name)?;
            if commands.is_empty() {
                continue;
            }
            let left = || user_hooks::taken_away(kind, &text, name, files::before(&at).as_deref());
            let quiet = |now: String| commands_of(&now, name).is_some_and(|all| all.is_empty());
            let goes = at == own && super::writable(&place).is_ok() && left().is_some_and(quiet);
            let at = at.display().to_string();
            all.insert(at.clone(), (Calls { at, commands }, goes));
        }
    }
    Some(all.into_values().collect())
}

// None when it says something nobody can read: whatever is wrong in it may be put right.
fn commands_of(text: &str, name: &str) -> Option<Vec<String>> {
    if text.trim().is_empty() {
        return Some(Vec::new());
    }
    json::value(text).map(|doc| within(&doc, name))
}

fn within(doc: &Value, name: &str) -> Vec<String> {
    match doc {
        Value::String(said) => whole(said.clone(), name),
        Value::Array(all) => {
            let found: Vec<String> = all.iter().flat_map(|one| within(one, name)).collect();
            match found.is_empty() {
                true => whole(words(all), name),
                false => found,
            }
        }
        Value::Object(all) => {
            let apart = all.values().filter_map(Value::as_str);
            let found: Vec<String> = apart.flat_map(|said| whole(said.into(), name)).collect();
            if !found.is_empty() {
                return found;
            }
            // Some agents keep the program in one key and what it is given in another.
            let lists = || all.values().filter_map(Value::as_array).flatten();
            let told = words(all.get("command").into_iter().chain(lists()));
            let any = words(all.values().chain(lists()));
            let found = [told, any].into_iter().map(|said| whole(said, name));
            found
                .into_iter()
                .find(|found| !found.is_empty())
                .unwrap_or_else(|| all.values().flat_map(|one| within(one, name)).collect())
        }
        _ => Vec::new(),
    }
}

fn words<'a>(all: impl IntoIterator<Item = &'a Value>) -> String {
    let said = all.into_iter().filter_map(Value::as_str);
    said.collect::<Vec<_>>().join(" ")
}

fn whole(said: String, name: &str) -> Vec<String> {
    let apart = |one: char| one.is_whitespace() || "\"'`=;&|()".contains(one);
    let has = |word: &str| {
        said.split(apart)
            .any(|one| one.trim_matches(['\\', '^']) == word)
    };
    match has("run-hook") && has(name) {
        true => vec![said],
        false => Vec::new(),
    }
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
