//! How a page of Tisty's own settings stands, and nothing of what is in it.

use std::sync::Mutex;

use serde_json::Value;
use tauri::Manager;
use tisty_plugin::calls::settings::{SectionChecked, SectionState, SettingsCheck, SettingsSection};
use tisty_plugin::calls::{Call, Fault, Refused, json, read};

use crate::plugins::asking::called::Called;
use crate::plugins::calls::notices::on_screen;
use crate::{Session, held};

pub fn answer(called: &Called<'_>) -> Result<Value, Fault> {
    if called.door.name != SettingsCheck::NAME {
        return Err(Refused::Unknown.into());
    }
    let section = read::<SettingsCheck>(called.args)?.section;
    let session = called.app.state::<Mutex<Session>>();
    let state = stands(section, held(&session).config.muted());
    Ok(json(&SectionChecked { state })?)
}

fn stands(section: SettingsSection, muted: &[String]) -> Option<SectionState> {
    match section {
        SettingsSection::Notices if on_screen(muted) => Some(SectionState::On),
        SettingsSection::Notices => Some(SectionState::Off),
        // The window finishes it, for only there is it known how the agents stand.
        SettingsSection::Agents => None,
        SettingsSection::Window | SettingsSection::Writing | SettingsSection::Storage => None,
    }
}

#[cfg(test)]
#[path = "settings_test.rs"]
mod tests;
