use std::path::Path;
use std::sync::Mutex;

use serde::Serialize;
use tauri::Manager;
use tisty_carrier::{Last, Lasts};
use tisty_core::model::Kept;
use tisty_core::{DeviceId, State};

use crate::sealing::{plain_of, refused_by, word_here};
use crate::{Answer, Session, elsewhere, held};

/// A file of the cloud that does not open with its key and nobody has sent again yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Damaged {
    /// Its name in the cloud, which no other has.
    pub at: String,
    pub name: String,
    /// The computers the log knows to have it whole.
    pub on: Vec<String>,
}

/// Asked when the card opens, as only the provider tells what was set aside there.
#[tauri::command(async)]
pub async fn sealing_damaged(session: tauri::State<'_, Mutex<Session>>) -> Answer<Vec<Damaged>> {
    let (plain, home, at) = plain_of(&session)?;
    if !turned_once(&held(&session), &home) {
        return Ok(Vec::new());
    }
    let names = elsewhere(move || tisty_carrier::still_damaged(&*plain, &home))
        .await?
        .map_err(|hitch| refused_by(hitch, &at.provider))?;
    let session = held(&session);
    Ok(names
        .iter()
        .filter_map(|name| known(&session.state, name))
        .collect())
}

// Only a turn sets anything aside, and asking lists the whole cloud.
fn turned_once(session: &Session, home: &Path) -> bool {
    tisty_carrier::sealed_in(&word_here(home)).is_some_and(|said| said.turned > 0)
        || !session.state.unsealed_at.is_empty()
}

// Only an attachment waits there for a computer to send it again: a document goes with the turn, or stops it.
fn known(state: &State, name: &str) -> Option<Damaged> {
    state.kept.contains_key(name).then(|| Damaged {
        at: name.to_string(),
        name: name.rsplit('/').next().unwrap_or(name).to_string(),
        on: state
            .holders
            .get(name)
            .into_iter()
            .flatten()
            .filter_map(|device| called(state, device))
            .collect(),
    })
}

fn called(state: &State, device: &DeviceId) -> Option<String> {
    let here = state.devices.contains(device) && !state.dropped.contains(device);
    here.then(|| state.called(device))
}

/// What a turn may put in the place of a document that does not open, asked of the log each time.
pub(crate) fn lasts(app: &tauri::AppHandle) -> Lasts {
    let data = held(&app.state::<Mutex<Session>>())
        .paths
        .data()
        .to_path_buf();
    let app = app.clone();
    Lasts {
        data,
        said: Box::new(move |file| last_text(&app.state::<Mutex<Session>>(), file)),
    }
}

pub(crate) fn last_text(session: &Mutex<Session>, file: &str) -> Option<Last> {
    {
        let mut session = held(session);
        session.reload().ok()?;
        if session.set_aside || session.stale() {
            return None;
        }
        if let Some(kept) = filed(&session.state, file) {
            return kept.print.clone().map(Last::Said);
        }
    }
    crate::sealing::deleted_for_good(session)?
        .contains(file)
        .then_some(Last::Deleted)
}

fn filed<'a>(state: &'a State, file: &str) -> Option<&'a Kept> {
    let binned = state.trash.values().map(|row| &row.kept);
    state
        .docs
        .values()
        .chain(binned)
        .find(|one| one.file == file)
}

/// The documents that stop a turn, each with the other computers that wrote its last text.
pub(crate) fn stopping(session: &Session, files: &[String]) -> Vec<Damaged> {
    let on = |kept: &Kept| {
        kept.told
            .iter()
            .filter(|(_, print)| Some(*print) == kept.print.as_ref())
            .map(|(who, _)| DeviceId(who.clone()))
            .filter(|who| *who != session.config.device_id)
            .filter_map(|who| called(&session.state, &who))
            .collect()
    };
    files
        .iter()
        .map(|file| {
            let kept = filed(&session.state, file);
            Damaged {
                at: file.clone(),
                name: kept
                    .and_then(|kept| kept.title.clone())
                    .unwrap_or_else(|| file.clone()),
                on: kept.map(on).unwrap_or_default(),
            }
        })
        .collect()
}

/// One this computer never let in has no name of its own here, so it goes by the one its id gives it.
pub(crate) fn named(state: &State, who: Vec<String>) -> Vec<String> {
    who.into_iter()
        .map(DeviceId)
        .map(|who| called(state, &who).unwrap_or_else(|| tisty_core::config::nicknamed(&who.0)))
        .collect()
}

#[cfg(test)]
#[path = "damaged_test.rs"]
mod tests;
