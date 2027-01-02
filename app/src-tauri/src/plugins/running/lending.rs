//! The plugins that draw the blocks of each document the window has open.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use tisty_core::State;
use tisty_core::model::Kept;
use tisty_plugin::record::Installed;

use crate::plugins::door::lending::lends;
use crate::plugins::kept::approved::Approved;
use crate::{Answer, Refusal, Session, held};

pub(crate) fn lent(
    state: &State,
    records: &[Installed],
    files: &[String],
) -> BTreeMap<String, Vec<String>> {
    let asked: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    state
        .docs
        .values()
        .filter(|kept| asked.contains(kept.file.as_str()))
        .map(|kept| {
            let to = |record: &&Installed| lends(state, record, kept);
            (kept.file.clone(), named(records, to))
        })
        .collect()
}

fn named(records: &[Installed], to: impl Fn(&&Installed) -> bool) -> Vec<String> {
    let lent = records.iter().filter(to);
    lent.map(|record| record.id.clone()).collect()
}

// A page of a shared document goes by its place in it, never by its own file, so its blocks are lent only to whom
// every page of that document lends them.
pub(crate) fn lent_as_shared(state: &State, records: &[Installed], name: &str) -> Vec<String> {
    let (file, page) = name
        .split_once('/')
        .map_or((name, false), |(file, _)| (file, true));
    let Some(whole) = state.docs.values().find(|kept| kept.file == file) else {
        return Vec::new();
    };
    let pages: Vec<&Kept> = state
        .docs
        .values()
        .filter(|kept| page && kept.page_of == Some(whole.id))
        .collect();
    named(records, |record| {
        lends(state, record, whole) && pages.iter().all(|kept| lends(state, record, kept))
    })
}

pub(crate) fn as_shared(app: &tauri::AppHandle, name: &str) -> Vec<String> {
    use tauri::Manager;
    let records = app.state::<Approved>().records();
    let session = app.state::<Mutex<Session>>();
    lent_as_shared(&held(&session).state, &records, name)
}

pub(crate) fn asked_by_tisty(label: &str) -> Answer<()> {
    (label == "main")
        .then_some(())
        .ok_or_else(|| Refusal::of("notAllowed"))
}

#[tauri::command(async)]
pub fn plugin_blocks_lent(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    files: Vec<String>,
) -> Answer<BTreeMap<String, Vec<String>>> {
    asked_by_tisty(window.label())?;
    let records = approved.records();
    Ok(lent(&held(&session).state, &records, &files))
}
