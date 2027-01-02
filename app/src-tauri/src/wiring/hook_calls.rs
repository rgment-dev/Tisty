//! Whether anything calls a hook of the person's still. Taking its approval back rests on this, so what is not known is
//! never taken for a no.

use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_json::Value;
use tisty_core::api::programs::scripts;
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

/// The files of those assistants that call that script, by the name other programs call it with. One that does not read
/// is not among them.
pub fn scripted(place: &Place, key: &str, asked: &[String]) -> Vec<String> {
    let calls =
        |one: &Theirs| said_in(&one.text, Said::Script(key)).is_some_and(|all| !all.is_empty());
    let all = theirs(place, asked).into_iter().flatten().filter(calls);
    all.map(|one| one.at.display().to_string()).collect()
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

/// A file an assistant reads hooks from.
struct Theirs {
    kind: hooks::Kind,
    place: Place,
    at: PathBuf,
    text: String,
    /// Whether it is the one Tisty writes in.
    own: bool,
}

// None for each that cannot be told.
fn theirs(place: &Place, asked: &[String]) -> Vec<Option<Theirs>> {
    // Tisty never wrote in the files of one it does not know.
    let known = asked.iter().filter_map(|id| {
        let client = id.split_once('@').map_or(id.as_str(), |(one, _)| one);
        Some((id, hooks::kind(client)?))
    });
    known
        .flat_map(|(id, kind)| of_one(place, id, kind).unwrap_or_else(|| vec![None]))
        .collect()
}

fn of_one(place: &Place, id: &str, kind: hooks::Kind) -> Option<Vec<Option<Theirs>>> {
    let (_, place) = super::agent_place_left(place, id)?;
    let own = kind.file(&place)?;
    let folder = own.parent()?;
    if let Err(why) = std::fs::read_dir(folder)
        && why.kind() != ErrorKind::NotFound
    {
        return None;
    }
    let others = found_hooks::files(kind, &place);
    let others = others.into_iter().filter(|at| *at != own);
    let all = others.map(|at| (at, false)).chain([(own.clone(), true)]);
    let read = |(at, own): (PathBuf, bool)| {
        Some(Theirs {
            kind,
            place: place.clone(),
            text: files::text(&at).ok()?,
            at,
            own,
        })
    };
    Some(all.map(read).collect())
}

// Each file once, and whether taking Tisty's entry out leaves nothing in it that calls.
fn calling(place: &Place, name: &str, asked: &[String]) -> Option<Vec<(Calls, bool)>> {
    let mut all = BTreeMap::new();
    for one in theirs(place, asked) {
        let one = one?;
        let commands = commands_of(&one.text, name)?;
        if commands.is_empty() {
            continue;
        }
        let left =
            || user_hooks::taken_away(one.kind, &one.text, name, files::before(&one.at).as_deref());
        let quiet = |now: String| commands_of(&now, name).is_some_and(|all| all.is_empty());
        let goes = one.own && super::writable(&one.place).is_ok() && left().is_some_and(quiet);
        let at = one.at.display().to_string();
        all.insert(at.clone(), (Calls { at, commands }, goes));
    }
    Some(all.into_values().collect())
}

/// What a command may call: the hook of a name, or a script by its key and any of its lines.
#[derive(Clone, Copy)]
enum Said<'a> {
    Hook(&'a str),
    Script(&'a str),
}

impl Said<'_> {
    fn verb(self) -> &'static str {
        match self {
            Self::Hook(_) => "run-hook",
            Self::Script(_) => scripts::RUNS,
        }
    }

    fn is(self, word: &str) -> bool {
        match self {
            Self::Hook(name) => word == name,
            Self::Script(key) => word
                .strip_prefix(key)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(':')),
        }
    }
}

fn commands_of(text: &str, name: &str) -> Option<Vec<String>> {
    said_in(text, Said::Hook(name))
}

// None when it says something nobody can read: whatever is wrong in it may be put right.
fn said_in(text: &str, what: Said) -> Option<Vec<String>> {
    if text.trim().is_empty() {
        return Some(Vec::new());
    }
    json::value(text).map(|doc| within(&doc, what))
}

fn within(doc: &Value, what: Said) -> Vec<String> {
    match doc {
        Value::String(said) => whole(said.clone(), what),
        Value::Array(all) => {
            let found: Vec<String> = all.iter().flat_map(|one| within(one, what)).collect();
            match found.is_empty() {
                true => whole(words(all), what),
                false => found,
            }
        }
        Value::Object(all) => {
            let apart = all.values().filter_map(Value::as_str);
            let found: Vec<String> = apart.flat_map(|said| whole(said.into(), what)).collect();
            if !found.is_empty() {
                return found;
            }
            // Some agents keep the program in one key and what it is given in another.
            let lists = || all.values().filter_map(Value::as_array).flatten();
            let told = words(all.get("command").into_iter().chain(lists()));
            let any = words(all.values().chain(lists()));
            let found = [told, any].into_iter().map(|said| whole(said, what));
            found
                .into_iter()
                .find(|found| !found.is_empty())
                .unwrap_or_else(|| all.values().flat_map(|one| within(one, what)).collect())
        }
        _ => Vec::new(),
    }
}

fn words<'a>(all: impl IntoIterator<Item = &'a Value>) -> String {
    let said = all.into_iter().filter_map(Value::as_str);
    said.collect::<Vec<_>>().join(" ")
}

fn whole(said: String, what: Said) -> Vec<String> {
    let apart = |one: char| one.is_whitespace() || "\"'`=;&|()".contains(one);
    let mut words = said.split(apart).map(|one| one.trim_matches(['\\', '^']));
    match words.clone().any(|one| one == what.verb()) && words.any(|one| what.is(one)) {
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
