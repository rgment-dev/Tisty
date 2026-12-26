use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::Value;
use tisty_core::State;
use tisty_core::api::documents::docs::print_of_text;
use tisty_plugin::bridge::{Method, holds};
use tisty_plugin::calls::docs::DocsOpenLink;
use tisty_plugin::calls::fault::Fault;
use tisty_plugin::calls::{Refused, read};
use tisty_plugin::record::Installed;

use super::words::Words;
use super::{Approved, admitted, caught_up, doc_named, doc_reached, lacks, read_whole, why};
use crate::{Session, held};

const OPENS: &str = "ui.open";

// Told to the window alone: the plugin says which link of a document it reads, and never sees or picks the address.
fn aimed(
    state: &State,
    docs: &Path,
    record: &Installed,
    words: Option<&Words<'_>>,
    args: &Value,
) -> Result<String, Fault> {
    admitted(record, Method::DocsGet)?;
    if !holds(record, OPENS) {
        return Err(lacks::of(record, OPENS).into());
    }
    let DocsOpenLink { id, print, link } = read(args)?;
    let kept = doc_named(state, id.as_str())
        .filter(|kept| doc_reached(state, record, kept))
        .ok_or(Refused::Missing)?;
    let whole = read_whole(docs, &kept.file, words)?;
    if print_of_text(&whole) != print {
        return Err(Refused::Changed.into());
    }
    let at = usize::try_from(link).map_err(|_| Refused::Missing)?;
    tisty_markdown::link_at(&whole, at).ok_or_else(|| Refused::Missing.into())
}

#[tauri::command(async)]
pub fn plugin_link(
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
    args: Value,
) -> Result<String, Fault> {
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    if held(&session).behind() {
        let _ = caught_up(&session);
    }
    let (state, docs) = {
        let now = held(&session);
        (Arc::clone(&now.state), now.paths.docs())
    };
    let words = Words::of(&session, &record);
    aimed(&state, &docs, &record, Some(&words), &args).map_err(why::told_out)
}

#[cfg(test)]
#[path = "plugin_bridge_aimed_test.rs"]
mod tests;
