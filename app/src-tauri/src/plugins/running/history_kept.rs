//! What a plugin keeps in the history, as its settings show it and take it out.

use std::collections::BTreeSet;
use std::sync::Mutex;

use tisty_core::Paths;
use tisty_core::api::documents::history::named;
use tisty_core::witness::{self, Fact, channel};
use tisty_plugin::bridge::holds;
use tisty_plugin::record::Installed;

use crate::plugins::door::reach::doc_reached_by;
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::history_kept::{Shelves, let_go, shelves};
use crate::plugins::running::setup::main_or_its_own;
use crate::{Answer, Session, held};

const KEEP: &str = "history.keep";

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

/// Its plugin is gone: what it named stays, and the rest it had kept goes with it.
pub fn left(paths: &Paths, id: &str) {
    told_of(named::disowned(&paths.docs(), paths.data(), id));
}

/// What it may do changed: nothing more is kept for it on each change of a document it no longer keeps versions of.
pub fn heard(session: &Mutex<Session>, record: &Installed) {
    let (paths, reached) = {
        let now = held(session);
        let all = match holds(record, KEEP) {
            true => named::asked_each(now.paths.data(), &record.id),
            false => Vec::new(),
        };
        let reaches = |id: &String| {
            doc_named(&now.state, id)
                .is_some_and(|kept| doc_reached_by(&now.state, record, kept, KEEP))
        };
        let reached: BTreeSet<String> = all.into_iter().filter(reaches).collect();
        (now.paths.clone(), reached)
    };
    let still = |id: &str| reached.contains(id);
    told_of(named::stopped(
        &paths.docs(),
        paths.data(),
        &record.id,
        still,
    ));
}

fn told_of(done: tisty_core::Result<()>) {
    if let Err(why) = done {
        witness::warn(
            channel::STORE,
            "what a plugin had kept in the history could not be settled",
            &[("why", Fact::Why(why.to_string()))],
        );
    }
}
