//! The scripts a person approved for a plugin, as its settings show them.

use std::path::Path;
use std::sync::Mutex;

use serde::Serialize;
use tauri::Manager;
use tisty_core::api::programs::scripts::{self, State as Stands};
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::scripts::ScriptState;

use super::setup;
use crate::plugins::kept::scripts::{KEEP, WSL, changed, state_of, tells, told_at};
use crate::{Answer, Refusal, Session, held};

/// A script the person approved, as they see it in Settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Seen {
    name: String,
    at: Option<String>,
    distro: Option<String>,
    pub(crate) state: ScriptState,
    /// The person took back the folder it works in.
    pub(crate) taken: bool,
    /// Whether the plugin still has the permissions it runs with. Without them it does not.
    allowed: bool,
}

pub(crate) fn seen(home: &Path, owner: &str) -> Vec<Seen> {
    let record = tisty_plugin::approved::record(home, owner);
    let has = |id: &str| record.as_ref().is_some_and(|one| holds(one, id));
    let (keeps, in_a_distro) = (has(KEEP), has(WSL));
    scripts::standing(home, owner)
        .into_iter()
        .map(|one| Seen {
            taken: one.state == Stands::PlaceTaken,
            state: state_of(one.state),
            at: one.place.as_ref().map(told_at),
            allowed: keeps && (one.distro.is_none() || in_a_distro),
            distro: one.distro,
            name: one.name,
        })
        .collect()
}

#[tauri::command(async)]
pub fn plugin_scripts(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
) -> Answer<Vec<Seen>> {
    setup::main_or_its_own(&window, &id)?;
    let home = held(&session).paths.plugins();
    Ok(seen(&home, &id))
}

/// The person stops with the plugin they turned off all that would go on without it.
#[tauri::command(async)]
pub fn plugin_scripts_off(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
) -> Answer<()> {
    setup::main_or_its_own(&window, &id)?;
    let home = held(&session).paths.plugins();
    changed(&tells(window.app_handle()), &id, || {
        scripts::off_all(&home, &id, true).map_err(|_| Refusal::of("unwritable"))
    })
}

#[tauri::command(async)]
pub fn plugin_script_pause(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    name: String,
    paused: bool,
) -> Answer<()> {
    setup::main_or_its_own(&window, &id)?;
    let home = held(&session).paths.plugins();
    changed(&tells(window.app_handle()), &id, || {
        pause(&home, (&id, &name), paused)
    })
}

pub(crate) fn pause(home: &Path, (id, name): (&str, &str), paused: bool) -> Answer<()> {
    match scripts::pause(home, id, name, paused) {
        Ok(true) => Ok(()),
        Ok(false) => Err(Refusal::of("gone")),
        Err(_) => Err(Refusal::of("unwritable")),
    }
}

#[tauri::command(async)]
pub fn plugin_script_forget(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    name: String,
) -> Answer<()> {
    setup::main_or_its_own(&window, &id)?;
    let home = held(&session).paths.plugins();
    changed(&tells(window.app_handle()), &id, || {
        let gone = scripts::forget(&home, &id, &name);
        gone.map(|_| ()).map_err(|_| Refusal::of("unwritable"))
    })
}
