//! What only the window asks: whether the versions may be shown, and the yes to going back to one.

use std::sync::Mutex;

use serde_json::Value;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::things::Settled;
use tisty_plugin::calls::{Refused, read};
use tisty_plugin::placed::Places;
use tisty_plugin::record::Installed;

use super::RESTORE;
use super::answer::Past;
use crate::plugin_bridge::agents::again;
use crate::plugins::Pass;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::found::{caught_up, doc_named};
use crate::to_window::wrote_in;
use crate::{Session, held};

/// Whether it may ask to go back on that document, so Tisty may show its versions to the person.
pub(super) fn returns(now: &Session, record: &Installed, doc: &str) -> bool {
    let reached = |pass: Pass| {
        let kept = doc_named(&now.state, doc);
        kept.is_some_and(|kept| pass.reaches_doc(&now.state, kept, RESTORE))
    };
    asking(record).is_ok_and(reached)
}

fn asking(record: &Installed) -> Result<Pass, Refused> {
    again(record)(Method::named(RESTORE).ok_or(Refused::Unknown)?)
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
    known.is_some_and(|record| returns(&held(&session), &record, &doc))
}

/// The person said yes to the version they were shown: it is judged again, and a document that moved refuses.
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
    let refused = |why| crate::Refusal::of(crate::plugins::kept::why::undone(why));
    let pass = asking(&record).map_err(refused)?;
    crate::elsewhere(move || {
        let _asked = crate::UNFINISHED.after();
        let session = app.state::<Mutex<Session>>();
        let past = Past {
            session: &session,
            pass: &pass,
            stopped: &|| !pass.stands(&app.state::<Approved>()),
            for_once: &Places::default,
        };
        let (settled, stirred) = caught_up(&session)
            .and_then(|()| past.restored(&read(&args)?, &over))
            .map_err(|fault| fault.why)?;
        if let Some(stirred) = stirred {
            wrote_in(&app, stirred);
        }
        Ok(settled)
    })
    .await?
    .map_err(refused)
}
