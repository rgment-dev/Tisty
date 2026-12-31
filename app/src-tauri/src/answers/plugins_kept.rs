use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tisty_core::api::programs::plugin_data;
use tisty_core::event::{OWN, Op, OwnLetGo, Whose};
use tisty_plugin::record::Installed;

use crate::plugins::kept::record::record_of;
use crate::plugins::kept::synced::{by_hand, whose};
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
#[serde(rename_all = "camelCase")]
pub struct DataKept {
    here: Room,
    synced: Room,
    /// On all their computers too, what one installed by hand with the same id kept: it does not see it.
    by_hand: Room,
    /// Of what it keeps on all their computers, how much counts for the limit, and the limit.
    taken: usize,
    most: usize,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Part {
    Here,
    Synced,
    ByHand,
}

fn kept(session: &Session, record: &Installed) -> Result<DataKept, tisty_plugin::calls::Refused> {
    let far = |whose: &Whose| {
        let held = session.state.plugin_data.usage(whose, OWN);
        Room {
            keys: held.keys,
            bytes: held.bytes,
        }
    };
    Ok(DataKept {
        here: here(&session.paths.private(), &record.id)?,
        synced: far(&whose(record)),
        by_hand: by_hand(record).as_ref().map(far).unwrap_or_default(),
        taken: session.state.room_taken(&whose(record), OWN).bytes,
        most: plugin_data::LARGEST_DRAWER,
    })
}

fn here(private: &Path, id: &str) -> Result<Room, tisty_plugin::calls::Refused> {
    let names = crate::plugins::kept::own::every(private, id)?;
    let aside = crate::plugins::kept::aside::read(private, id)?;
    let named = names.iter();
    let hung = aside.all().map(|(slot, one)| (&slot.key, &one.value));
    let sizes = named.chain(hung);
    Ok(sizes.fold(Room::default(), |all, (key, value)| Room {
        keys: all.keys + 1,
        bytes: all.bytes + key.len() + value.to_string().len(),
    }))
}

/// What it kept for every computer goes from each of them. The person's own word, and never the plugin's.
pub(super) fn let_go(session: &mut Session, whose: Whose) -> tisty_core::Result<()> {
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

/// Lets go of one part of what a plugin keeps, and of no other.
#[tauri::command(async)]
pub fn plugin_data_clear(
    id: String,
    part: Part,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<()> {
    use tauri::Manager;
    plugin_setup::main_or_its_own(&window, &id)?;
    caught_up(&session)?;
    let mut now = held(&session);
    let record = record_of(&now.paths.plugins(), &id)?;
    match part {
        Part::Synced => let_go(&mut now, whose(&record))?,
        Part::ByHand => by_hand(&record).map_or(Ok(()), |whose| let_go(&mut now, whose))?,
        Part::Here => crate::plugins::kept::own::emptied(&now.paths.private(), &id)
            .map_err(|_| Refusal::of("unwritable"))?,
    }
    drop(now);
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_next::live::moved(
        window.app_handle(),
        tisty_plugin::watching::STORE,
        Some(&id),
    );
    plugin_setup::tell(window.app_handle(), window.label(), Changed::of(&id));
    Ok(())
}

#[cfg(test)]
#[path = "plugins_kept_test.rs"]
mod tests;
