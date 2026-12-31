use std::sync::Mutex;

use tisty_plugin::bridge::{KNOWS_OF_ASSISTANTS, holds};
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;

use crate::plugins::kept::approved::Approved;
use crate::{Session, held};

/// Whether the person lets assistants in, or nothing for a plugin that may not know.
#[tauri::command(async)]
pub fn plugin_assistants(
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
) -> Result<Option<bool>, Fault> {
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    Ok(told(&record, || let_in(&held(&session))))
}

/// As Settings shows it, and as a call that writes tasks finds it.
fn let_in(session: &Session) -> bool {
    session.seated_agent().is_some()
}

fn told(record: &Installed, let_in: impl FnOnce() -> bool) -> Option<bool> {
    KNOWS_OF_ASSISTANTS
        .iter()
        .any(|one| holds(record, one))
        .then(let_in)
}

#[cfg(test)]
#[path = "assistants_test.rs"]
mod tests;
