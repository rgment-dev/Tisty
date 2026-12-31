//! What the person sets for a plugin, in Settings and in its own window, and who is told that it changed.

use std::path::Path;
use std::sync::Mutex;

use serde_json::{Map, Value};
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::State;
use tisty_plugin::record::Installed;
use tisty_plugin::settings::Setting;
use zeroize::Zeroizing;

use crate::plugins::door::settings::{asked, lists_of, named};
use crate::plugins::kept::approved::approved_manifest;
use crate::plugins::kept::secrets::keep_declared;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::settings::Named;
use crate::plugins::kept::settings::{held_for, secret_set, set, still_there};
use crate::to_window::ToWindow;
use crate::viewing::plugin_setup;
use crate::{Answer, Refusal, Session, held};

/// Whether what the settings of a plugin say is no longer as it was.
#[cfg(tisty_flag = "plugin_api_next")]
pub fn moved(paths: &tisty_core::Paths, (was, now): (&State, &State), record: &Installed) -> bool {
    let (was, now) = (named(was, record), named(now, record));
    if (&was.folders, &was.lists) == (&now.folders, &now.lists) {
        return false;
    }
    let Some(manifest) = approved_manifest(&paths.plugins(), record) else {
        return false;
    };
    let settings = &manifest.contributes.settings;
    let held = |named: &Named| held_for(&paths.private(), &record.id, settings, named);
    held(&was) != held(&now)
}

fn schema_of(session: &Session, record: &Installed) -> Answer<Vec<Setting>> {
    approved_manifest(&session.paths.plugins(), record)
        .map(|manifest| manifest.contributes.settings)
        .ok_or_else(|| Refusal::of("gone"))
}

fn installed(cache: &Path, id: &str) -> Answer<Installed> {
    tisty_plugin::approved::record(cache, id)
        .filter(|record| asked(record).is_ok())
        .ok_or_else(|| Refusal::of("notAllowed"))
}

#[tauri::command(async)]
pub fn plugin_settings(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
) -> Answer<Map<String, Value>> {
    plugin_setup::main_or_its_own(&window, &id)?;
    let (private, settings, named) = {
        let session = held(&session);
        let record = installed(&session.paths.plugins(), &id)?;
        let settings = schema_of(&session, &record)?;
        let named = named(&session.state, &record);
        (session.paths.private(), settings, named)
    };
    // One that could not be let go now is still never sent: it is told only for the host it was given for.
    let _ = keep_declared(&private, &id, &settings);
    Ok(held_for(&private, &id, &settings, &named))
}

/// The lists a setting of that plugin may name, by their ids.
#[tauri::command(async)]
pub fn plugin_setting_lists(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
) -> Answer<Vec<String>> {
    plugin_setup::main_or_its_own(&window, &id)?;
    let session = held(&session);
    let record = installed(&session.paths.plugins(), &id)?;
    Ok(lists_of(&session.state, &record))
}

#[tauri::command(async)]
pub fn plugin_setting_set(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    setting: String,
    value: Value,
) -> Answer<Map<String, Value>> {
    plugin_setup::main_or_its_own(&window, &id)?;
    let now = {
        let session = held(&session);
        let record = installed(&session.paths.plugins(), &id)?;
        let settings = schema_of(&session, &record)?;
        let named = named(&session.state, &record);
        set(
            &session.paths.private(),
            &id,
            &settings,
            &named,
            &setting,
            value,
        )?
    };
    let _ = ToWindow::PluginSettings(id).everywhere(&app);
    Ok(now)
}

/// Keeps what the person wrote for a plugin to send, or lets it go with none. It answers whether there is one, never it.
#[tauri::command(async)]
pub fn plugin_secret_set(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    setting: String,
    value: Option<String>,
) -> Answer<Map<String, Value>> {
    let value = value.map(Zeroizing::new);
    plugin_setup::main_or_its_own(&window, &id)?;
    let (paths, settings, named) = {
        let session = held(&session);
        let record = installed(&session.paths.plugins(), &id)?;
        let settings = schema_of(&session, &record)?;
        let named = named(&session.state, &record);
        (session.paths.clone(), settings, named)
    };
    let private = paths.private();
    // The system may stop to ask the person, so nothing of Tisty's waits on it.
    secret_set(
        &private,
        &id,
        &settings,
        &setting,
        value.as_deref().map(String::as_str),
    )?;
    still_there(&paths, &id)?;
    let now = held_for(&private, &id, &settings, &named);
    let _ = ToWindow::PluginSettings(id).everywhere(&app);
    Ok(now)
}
