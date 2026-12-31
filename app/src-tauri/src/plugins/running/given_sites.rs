//! The sites the person gave each plugin, as its settings show them.

use std::sync::Mutex;

use crate::plugins::kept::given_sites::{Given, private_of, read, take_back};
use crate::plugins::running::setup::main_or_its_own;
use crate::{Answer, Refusal, Session};

/// The sites the person gave that plugin, for its settings.
#[tauri::command(async)]
pub fn plugin_given_sites(
    id: String,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<Vec<Given>> {
    let private = private_of(&session, &id)?;
    read(&private, &id).map_err(|_| Refusal::of("unwritable"))
}

/// Taken back from the next send on, and from one under way.
#[tauri::command(async)]
pub fn plugin_given_site_forget(
    window: tauri::WebviewWindow,
    id: String,
    site: String,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<()> {
    main_or_its_own(&window, &id)?;
    let private = private_of(&session, &id)?;
    take_back(&private, &id, &site)
}
