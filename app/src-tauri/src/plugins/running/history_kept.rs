//! What a plugin keeps in the history, as its settings show it and take it out.

use std::sync::Mutex;

use crate::plugins::kept::history_kept::{Shelves, let_go, shelves};
use crate::plugins::running::setup::main_or_its_own;
use crate::{Answer, Session};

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
