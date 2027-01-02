//! What the window asks of the versions of a document.

use std::sync::Mutex;

use serde_json::Value;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::things::Settled;
use tisty_plugin::record::Installed;

use super::pass::again;
use crate::plugins::Pass;
use crate::plugins::calls::history::RESTORE;
use crate::plugins::calls::history::returned::{gone_back, returns};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::why::undone;
use crate::to_window::wrote_in;
use crate::{Session, held};

fn asking(record: &Installed) -> Result<Pass, Refused> {
    again(record)(Method::named(RESTORE).ok_or(Refused::Unknown)?)
}

fn returned(now: &Session, record: &Installed, doc: &str) -> bool {
    asking(record).is_ok_and(|pass| returns(now, &pass, doc))
}

/// Told to the window alone, which opens the versions or not and says neither to the plugin.
#[tauri::command(async)]
pub fn plugin_history_returns(
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
    doc: String,
) -> bool {
    let known = approved.record(&id).filter(|_| caught_up(&session).is_ok());
    known.is_some_and(|record| returned(&held(&session), &record, &doc))
}

/// The person said yes to the version they were shown.
#[tauri::command]
pub async fn plugin_history_yes(
    window: tauri::WebviewWindow,
    approved: tauri::State<'_, Approved>,
    id: String,
    args: Value,
    over: String,
) -> crate::Answer<Settled> {
    use tauri::Manager;
    crate::plugins::kept::from_window::only(&window, "main")?;
    let app = window.app_handle().clone();
    let record = approved
        .record(&id)
        .ok_or_else(|| crate::Refusal::of("gone"))?;
    let refused = |why| crate::Refusal::of(undone(why));
    let pass = asking(&record).map_err(refused)?;
    crate::elsewhere(move || {
        let _asked = crate::UNFINISHED.after();
        let session = app.state::<Mutex<Session>>();
        let stopped = || !pass.stands(&app.state::<Approved>());
        let (settled, stirred) = gone_back(&session, &pass, (&args, &over), &stopped)?;
        if let Some(stirred) = stirred {
            wrote_in(&app, stirred);
        }
        Ok(settled)
    })
    .await?
    .map_err(refused)
}
