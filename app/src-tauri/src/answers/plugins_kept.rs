use std::path::Path;
use std::sync::Mutex;

use serde::Serialize;
use tisty_core::api::programs::plugin_data;
use tisty_core::event::{OWN, Op, OwnLetGo};
use tisty_plugin::record::Installed;

use super::record_of;
use crate::plugin_synced::whose;
use crate::session::caught_up;
use crate::viewing::plugin_setup::{self, Changed};
use crate::{Answer, Refusal, Session, held};

#[derive(Debug, Default, Serialize, PartialEq, Eq)]
pub struct Room {
    keys: usize,
    bytes: usize,
}

/// What a plugin keeps, for the person to see and let go of.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct DataKept {
    here: Room,
    synced: Room,
    /// Of what it keeps on all their computers, how much counts for the limit, and the limit.
    taken: usize,
    most: usize,
}

fn kept(session: &Session, record: &Installed) -> Result<DataKept, tisty_plugin::calls::Refused> {
    let held = session.state.plugin_data.usage(&whose(record), OWN);
    Ok(DataKept {
        here: here(&session.paths.private(), &record.id)?,
        synced: Room {
            keys: held.keys,
            bytes: held.bytes,
        },
        taken: session.state.room_taken(&whose(record), OWN).bytes,
        most: plugin_data::LARGEST_DRAWER,
    })
}

fn here(private: &Path, id: &str) -> Result<Room, tisty_plugin::calls::Refused> {
    let names = crate::plugin_own::every(private, id)?;
    let aside = crate::plugin_aside::read(private, id)?;
    let named = names.iter();
    let hung = aside.all().map(|(slot, one)| (&slot.key, &one.value));
    let sizes = named.chain(hung);
    Ok(sizes.fold(Room::default(), |all, (key, value)| Room {
        keys: all.keys + 1,
        bytes: all.bytes + key.len() + value.to_string().len(),
    }))
}

/// What it kept for every computer goes from each of them. The person's own word, and never the plugin's.
pub(super) fn let_go(session: &mut Session, record: &Installed) -> tisty_core::Result<()> {
    let whose = whose(record);
    if session.state.plugin_data.usage(&whose, OWN).keys == 0 {
        return Ok(());
    }
    let began = session.writes();
    session.commit_last(vec![Op::OwnLetGo {
        d: OwnLetGo {
            whose,
            drawer: Some(OWN.to_owned()),
        },
    }])?;
    session.answered_fully(began);
    Ok(())
}

#[tauri::command(async)]
pub fn plugin_data(
    id: String,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<DataKept> {
    plugin_setup::main_or_its_own(&window, &id)?;
    caught_up(&session)?;
    let now = held(&session);
    let record = record_of(&now.paths.plugins(), &id)?;
    kept(&now, &record).map_err(|_| Refusal::of("unreadable"))
}

/// Lets go of what a plugin keeps on this computer, or of what it keeps for all of them.
#[tauri::command(async)]
pub fn plugin_data_clear(
    id: String,
    synced: bool,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<()> {
    use tauri::Manager;
    plugin_setup::main_or_its_own(&window, &id)?;
    caught_up(&session)?;
    let mut now = held(&session);
    let record = record_of(&now.paths.plugins(), &id)?;
    match synced {
        true => let_go(&mut now, &record).map_err(Refusal::from)?,
        false => crate::plugin_own::emptied(&now.paths.private(), &id)
            .map_err(|_| Refusal::of("unwritable"))?,
    }
    drop(now);
    plugin_setup::tell(window.app_handle(), window.label(), Changed::of(&id));
    Ok(())
}

#[cfg(test)]
#[path = "plugins_kept_test.rs"]
mod tests;
