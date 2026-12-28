use std::path::Path;
use std::sync::Mutex;

use serde::Serialize;
use tisty_core::{DeviceId, State};

use crate::sealing::{plain_of, refused_by, word_here};
use crate::{Answer, Session, elsewhere, held};

/// A file of the cloud that does not open with its key and nobody has sent again yet.
#[derive(Debug, PartialEq, Eq, Serialize)]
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

// One the person deleted since is nobody's loss, so it is not told.
fn known(state: &State, name: &str) -> Option<Damaged> {
    let called = |device: &DeviceId| {
        let here = state.devices.contains(device) && !state.dropped.contains(device);
        here.then(|| state.called(device))
    };
    let paper = name
        .strip_prefix("docs/")
        .and_then(|leaf| leaf.strip_suffix(".md"))
        .and_then(|file| state.docs.values().find(|one| one.file == file));
    if let Some(paper) = paper {
        let last = paper
            .told
            .iter()
            .filter(|(_, print)| Some(*print) == paper.print.as_ref());
        return Some(Damaged {
            at: name.to_string(),
            name: paper.title.clone().unwrap_or_else(|| paper.file.clone()),
            on: last
                .filter_map(|(who, _)| called(&DeviceId(who.clone())))
                .collect(),
        });
    }
    state.kept.contains_key(name).then(|| Damaged {
        at: name.to_string(),
        name: name.rsplit('/').next().unwrap_or(name).to_string(),
        on: state
            .holders
            .get(name)
            .into_iter()
            .flatten()
            .filter_map(called)
            .collect(),
    })
}

#[cfg(test)]
#[path = "damaged_test.rs"]
mod tests;
