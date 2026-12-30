use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use tisty_core::State;
use tisty_core::api::documents::policy::{self, Plugins};
use tisty_core::model::Kept;
use tisty_plugin::bridge::holds;
use tisty_plugin::fences;
use tisty_plugin::record::Installed;

use crate::plugin_bridge::{Approved, shut_to_plugins};
use crate::{Answer, Refusal, Session, held};

const DRAWS: &str = "ui.blocks";

// What none of these does is let the words of a block out, or into anything but that block, without the person's hand.
// Whatever is not here keeps a plugin out, what the API gains later too.
const KEEPS_THE_WORDS_IN: &[&str] = &[
    DRAWS,
    "ui.bars",
    "blocks.write",
    "ui.copy",
    "ui.save",
    "libraries.bundled",
];

/// Which plugin draws the mermaid fences here, and the language of the block at hand.
pub(crate) type Drawn<'a> = (Option<&'a str>, &'a str);

/// Whether it draws the mermaid fences in a document closed to plugins too, whoever made it, once Tisty reviewed it. What
/// it may still ask for counts as given: it would come with the words already read.
pub(crate) fn everywhere(record: &Installed, drawer: Option<&str>) -> bool {
    drawer == Some(record.id.as_str())
        && fences::reviewed(record.provenance)
        && holds(record, DRAWS)
        && record
            .declared
            .iter()
            .chain(&record.granted)
            .all(|grant| KEEPS_THE_WORDS_IN.contains(&grant.id.as_str()))
}

// A block is handed only its own fence, so what a plugin may read decides nothing here: only a document closed to
// plugins keeps it as code.
pub(crate) fn lends(state: &State, record: &Installed, kept: &Kept) -> bool {
    holds(record, DRAWS) && !closed(state, kept)
}

fn closed(state: &State, kept: &Kept) -> bool {
    let class = policy::class_unread(state, kept);
    policy::marked::held_unread(state, kept, class).plugins == Plugins::Hidden
}

// The diary draws its blocks and offers no window over them, to nobody.
pub(crate) fn opens_window(
    state: &State,
    record: &Installed,
    kept: &Kept,
    (drawer, language): Drawn,
) -> bool {
    if fences::is_mermaid(language) && everywhere(record, drawer) {
        return policy::class_unread(state, kept) != policy::DIARY;
    }
    !shut_to_plugins(state, &record.id, kept) && lends(state, record, kept)
}

fn lent(state: &State, records: &[Installed], files: &[String]) -> BTreeMap<String, Vec<String>> {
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
fn lent_as_shared(state: &State, records: &[Installed], name: &str) -> Vec<String> {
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

fn asked_by_tisty(label: &str) -> Answer<()> {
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

#[cfg(test)]
#[path = "plugin_lending_test.rs"]
mod tests;
