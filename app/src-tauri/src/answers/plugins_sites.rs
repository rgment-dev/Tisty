use std::collections::BTreeSet;
use std::sync::Mutex;

use crate::plugins::kept::record::record_of;
use crate::viewing::plugin_setup::{self, Changed};
use crate::{Answer, Session, held};

/// The sites the person lets that plugin open without asking.
#[tauri::command(async)]
pub fn plugin_sites(
    id: String,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<BTreeSet<String>> {
    let paths = held(&session).paths.clone();
    record_of(&paths.plugins(), &id)?;
    Ok(crate::plugins::kept::sites::always(&paths.private(), &id))
}

#[tauri::command(async)]
pub fn plugin_site_withdraw(
    id: String,
    site: String,
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<()> {
    plugin_setup::main_or_its_own(&window, &id)?;
    let private = held(&session).paths.private();
    crate::plugins::kept::sites::withdraw(&private, &id, &site)?;
    plugin_setup::tell(&app, window.label(), Changed::of(&id));
    Ok(())
}
