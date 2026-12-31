use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::Serialize;
use tisty_core::api::documents::history::named;

use crate::viewing::plugin_setup::main_or_its_own;
use crate::{Answer, Session, held};

/// What one plugin has kept in the history, for the person to see and take out.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shelves {
    bytes: u64,
    most: u64,
    days: u32,
    docs: Vec<OfADoc>,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct OfADoc {
    id: String,
    /// None when the document is here no more, or has no title.
    title: Option<String>,
    versions: usize,
    named: usize,
    bytes: u64,
    /// Each change of it is kept.
    each: bool,
}

pub fn shelves(session: &Mutex<Session>, plugin: &str) -> Shelves {
    let (data, days) = {
        let now = held(session);
        (now.paths.data().to_path_buf(), now.config.history_days())
    };
    let mut docs: BTreeMap<String, OfADoc> = BTreeMap::new();
    for one in named::kept_for(&data, plugin) {
        let doc = docs.entry(one.id).or_default();
        doc.versions += 1;
        doc.named += usize::from(one.keep.name.is_some());
        doc.bytes += one.bytes;
    }
    for id in named::asked_each(&data, plugin) {
        docs.entry(id).or_default().each = true;
    }
    let now = held(session);
    let title = |id: &str| {
        let mut all = now.state.docs.values();
        all.find(|one| one.file == id)
            .and_then(|one| one.title.clone())
            .filter(|title| !title.trim().is_empty())
    };
    let mut docs: Vec<OfADoc> = docs
        .into_iter()
        .map(|(id, doc)| OfADoc {
            title: title(&id),
            id,
            ..doc
        })
        .collect();
    docs.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.id.cmp(&b.id)));
    Shelves {
        bytes: docs.iter().map(|one| one.bytes).sum(),
        most: named::ONE_WEIGHS_AT_MOST,
        days,
        docs,
    }
}

/// How many versions with a name it has kept, of every document: they outlive it unless the person says otherwise.
// The question before a plugin is taken away says it.
#[allow(dead_code)]
pub fn named_by(session: &Mutex<Session>, plugin: &str) -> usize {
    let data = held(session).paths.data().to_path_buf();
    let all = named::kept_for(&data, plugin).into_iter();
    all.filter(|one| one.keep.name.is_some()).count()
}

pub fn let_go(session: &Mutex<Session>, plugin: &str, doc: Option<&str>) -> Answer<()> {
    let paths = held(session).paths.clone();
    Ok(named::dropped(&paths.docs(), paths.data(), plugin, doc)?)
}

#[tauri::command(async)]
pub fn plugin_history_kept(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
) -> Answer<Shelves> {
    main_or_its_own(&window, &id)?;
    Ok(shelves(&session, &id))
}

/// Only what this plugin asked for: the person's own versions, and what another asked for, stay.
#[tauri::command(async)]
pub fn plugin_history_let_go(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    doc: Option<String>,
) -> Answer<()> {
    main_or_its_own(&window, &id)?;
    let_go(&session, &id, doc.as_deref())
}

#[cfg(test)]
#[path = "history_kept_test.rs"]
mod tests;
