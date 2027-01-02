use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use tisty_core::Paths;
use tisty_core::api::documents::awaiting::Shelf;
use tisty_core::api::documents::history::named;
use tisty_core::api::programs::held_drafts::{Draft, HeldDrafts, Refused};
use tisty_core::event::Whose;
use tisty_core::model::Kept;
use tisty_core::state::State;

use crate::plugins::kept::drafts;
use crate::plugins::kept::synced;
use crate::plugins::running::setup;
use crate::{Answer, Refusal, Session, held};

/// What outlives a plugin.
#[derive(Debug, Default, Serialize, PartialEq, Eq)]
pub struct Staying {
    /// Of the person's documents, those it kept under a name: they stay in the history of each.
    versions: usize,
    unsaved: usize,
    /// Proposed and not decided. With the plugin gone, the person can only discard them.
    proposed: usize,
    /// Changes it asked for that wait for the person. These do go with it.
    calls: usize,
}

/// Words the person wrote in a plugin that is gone, which never went into a document.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct LeftText {
    id: String,
    plugin: String,
    to: &'static str,
    /// None when the document is here no more; empty when it has no title.
    title: Option<String>,
    text: String,
    at: String,
}

/// By each text, what its plugin was called when it went: its id alone tells the person nothing.
type Names = BTreeMap<String, String>;

static NAMING: Mutex<()> = Mutex::new(());

fn names_at(paths: &Paths) -> PathBuf {
    paths.plugin_drafts().join("left-names.json")
}

fn names(at: &Path) -> Names {
    let bytes = std::fs::read(at).ok();
    let said = bytes.and_then(|bytes| serde_json::from_slice(&bytes).ok());
    said.unwrap_or_default()
}

/// A text with no name is still told, by the id of its plugin.
fn renamed(paths: &Paths, change: impl FnOnce(&mut Names)) {
    let _one = NAMING.lock().unwrap_or_else(PoisonError::into_inner);
    let at = names_at(paths);
    let was = names(&at);
    let mut now = was.clone();
    change(&mut now);
    if now != was
        && let Ok(bytes) = serde_json::to_vec(&now)
    {
        let _ = tisty_core::store::write_atomic(&at, &bytes);
    }
}

/// Said once the plugin is gone, of the texts it held until then.
pub fn called(paths: &Paths, texts: Vec<String>, name: &str) {
    if !texts.is_empty() {
        let each = texts.into_iter().map(|text| (text, name.to_owned()));
        renamed(paths, |names| names.extend(each));
    }
}

fn staying(paths: &Paths, whose: &Whose) -> Answer<Staying> {
    let id = &whose.plugin;
    let kept = named::kept_for(paths.data(), id).into_iter();
    // Only of the very one installed: what another of that id proposed can no longer be taken, whether this one goes or not.
    let shelf = Shelf::of(paths);
    let (proposed, calls) = (shelf.undecided(whose), shelf.calls_of(whose));
    Ok(Staying {
        versions: kept.filter(|one| one.keep.name.is_some()).count(),
        unsaved: drafts::held_by(paths, id).map_err(unreadable)?.len(),
        proposed: proposed.map_err(|_| Refusal::of("unreadable"))?,
        calls: calls.map_err(|_| Refusal::of("unreadable"))?,
    })
}

fn unreadable(_: Refused) -> Refusal {
    Refusal::of("unreadable")
}

fn all(paths: &Paths, state: &State) -> Answer<Vec<LeftText>> {
    let left = HeldDrafts::at(paths).left().map_err(unreadable)?;
    let names = names(&names_at(paths));
    Ok(left
        .into_iter()
        .map(|one| told(one, &names, state))
        .collect())
}

fn told(one: Draft, names: &Names, state: &State) -> LeftText {
    let title = |file: &str| {
        let binned = state.trash.values().map(|row| &row.kept);
        let mut all = state.docs.values().chain(binned);
        let kept: Option<&Kept> = all.find(|kept| kept.file == file);
        kept.map(|kept| kept.title.clone().unwrap_or_default())
    };
    let named = names.get(&one.id).cloned();
    LeftText {
        plugin: named.unwrap_or_else(|| drafts::id_in(&one.plugin).to_owned()),
        to: if one.to.is_new() { "new" } else { "doc" },
        title: one.to.doc().and_then(title),
        id: one.id,
        text: one.text,
        at: one.at.to_string(),
    }
}

fn let_go(paths: &Paths, ids: Vec<String>) -> Answer<()> {
    let held = HeldDrafts::at(paths);
    for id in ids {
        match held.left_let_go(&id) {
            Ok(()) | Err(Refused::Missing) => renamed(paths, |names| drop(names.remove(&id))),
            Err(Refused::Invalid) => return Err(Refusal::of("invalid")),
            Err(_) => return Err(Refusal::of("unwritable")),
        }
    }
    Ok(())
}

#[tauri::command(async)]
pub fn plugin_staying(
    id: String,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<Staying> {
    setup::main_or_its_own(&window, &id)?;
    let paths = held(&session).paths.clone();
    let record = crate::plugins::kept::record::record_of(&paths.plugins(), &id)?;
    staying(&paths, &synced::whose(&record))
}

#[tauri::command(async)]
pub fn plugins_left(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<Vec<LeftText>> {
    crate::plugins::kept::from_window::only_main(&window)?;
    let (paths, state) = {
        let now = held(&session);
        (now.paths.clone(), std::sync::Arc::clone(&now.state))
    };
    all(&paths, &state)
}

/// The person's word, and only of those they were asked about: one left meanwhile stays.
#[tauri::command(async)]
pub fn plugins_left_let_go(
    ids: Vec<String>,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<()> {
    crate::plugins::kept::from_window::only_main(&window)?;
    let paths = held(&session).paths.clone();
    let_go(&paths, ids)
}

#[cfg(test)]
#[path = "left_test.rs"]
mod tests;
