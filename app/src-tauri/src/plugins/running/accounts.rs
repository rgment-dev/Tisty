//! The accounts a person signed in to for a plugin, as its settings show them.

use std::sync::Mutex;

use serde::Serialize;

use super::setup;
use crate::plugins::kept::accounts;
use crate::plugins::kept::given_sites::private_of;
use crate::{Answer, Refusal, Session};

#[derive(Debug, Serialize)]
pub struct Told {
    name: String,
    service: String,
    sites: Vec<String>,
}

/// The accounts the person signed in to for that plugin, for its settings.
#[tauri::command(async)]
pub fn plugin_accounts(id: String, session: tauri::State<'_, Mutex<Session>>) -> Answer<Vec<Told>> {
    let private = private_of(&session, &id)?;
    let all = accounts::all(&private, &id).map_err(|_| Refusal::of("unwritable"))?;
    Ok(all
        .into_iter()
        .map(|(name, one)| Told {
            name,
            service: one.service(),
            sites: one.sites,
        })
        .collect())
}

/// Its key is erased from this computer, and from then on nothing goes with it.
#[tauri::command(async)]
pub fn plugin_account_forget(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
    name: String,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<()> {
    setup::main_or_its_own(&window, &id)?;
    let private = private_of(&session, &id)?;
    accounts::let_go(&private, &id, &name).map_err(|_| Refusal::of("unwritable"))?;
    setup::tell(&app, window.label(), setup::Changed::of(&id));
    Ok(())
}
