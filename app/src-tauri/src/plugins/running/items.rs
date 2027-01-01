//! The entries of each plugin as the window draws them, and what a menu opens on as each plugin sees it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tisty_core::State;
use tisty_plugin::bridge::{Target, reaches};
use tisty_plugin::contributes::Bar;
use tisty_plugin::record::Installed;

use crate::plugins::door::folders::folder_reached;
use crate::plugins::door::reach::{doc_reached, task_within};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::cards::kind;
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::items::{At, Item, Items};
use crate::{Session, held};

#[tauri::command]
pub fn plugin_items(
    window: tauri::WebviewWindow,
    items: tauri::State<'_, Items>,
    approved: tauri::State<'_, Approved>,
) -> Vec<Item> {
    items.standing(&approved, beside_main(window.label()))
}

fn beside_main(label: &str) -> At<'_> {
    (label != "main").then_some(label)
}

#[tauri::command]
pub fn plugin_items_forget(
    window: tauri::WebviewWindow,
    items: tauri::State<'_, Items>,
    id: String,
) {
    items.forget(&id, beside_main(window.label()));
}

/// Lets go of what each number says: it is in the language Tisty spoke before. The number stays, and
/// it answers which plugins have one to say again.
#[tauri::command]
pub fn plugin_items_unlabel(
    window: tauri::WebviewWindow,
    items: tauri::State<'_, Items>,
) -> BTreeSet<String> {
    items.unlabel(beside_main(window.label()))
}

/// What a menu opens on, as each plugin that may read it sees it; the others are left out.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Seen {
    locked: bool,
    archived: bool,
    by: BTreeMap<String, Option<String>>,
}

fn seen(state: &State, records: &[Installed], at: Bar, id: &str) -> Option<Seen> {
    let by = |sees: &dyn Fn(&Installed) -> bool, kind: &dyn Fn(&Installed) -> Option<String>| {
        let them = records.iter().filter(|one| sees(one));
        them.map(|one| (one.id.clone(), kind(one))).collect()
    };
    match at {
        Bar::Doc => {
            let kept = doc_named(state, id)?;
            Some(Seen {
                locked: state.shut(kept.id),
                archived: state.held_away(kept),
                by: by(&|one| doc_reached(state, one, kept), &|one| {
                    Some(kind(state, &one.id, kept))
                }),
            })
        }
        Bar::Task => {
            let task = state.tasks.get(&id.parse().ok()?)?;
            Some(Seen {
                by: by(&|one| task_within(one, task), &|_| None),
                ..Seen::default()
            })
        }
        Bar::Folder => {
            let folder = state.folders.get(&id.parse().ok()?)?;
            Some(Seen {
                archived: state.folder_away(folder.id),
                by: by(&|one| folder_reached(state, one, folder.id), &|_| None),
                ..Seen::default()
            })
        }
        Bar::List => {
            let list = state.lists.get(&id.parse().ok()?)?;
            let named = list.id.to_string();
            let target = Target::Task { list: Some(&named) };
            Some(Seen {
                archived: list.archived,
                by: by(&|one| reaches(one, "tasks.read", target), &|_| None),
                ..Seen::default()
            })
        }
        Bar::View | Bar::Block => None,
    }
}

/// The plugins that may read what a menu opens on.
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn readers(state: &State, records: &[Installed], at: Bar, id: &str) -> BTreeSet<String> {
    let seen = seen(state, records, at, id).unwrap_or_default();
    seen.by.into_keys().collect()
}

#[tauri::command(async)]
pub fn plugin_sees(
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    at: Bar,
    id: String,
) -> Seen {
    let state = Arc::clone(&held(&session).state);
    seen(&state, &approved.records(), at, &id).unwrap_or_default()
}

#[cfg(test)]
#[path = "items_test.rs"]
mod tests;
