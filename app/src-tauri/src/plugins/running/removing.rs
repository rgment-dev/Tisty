use std::sync::Mutex;

use tauri::Manager;

use super::installing::removed;
#[cfg(tisty_flag = "plugin_api_next")]
use super::{data_shown, left};
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::carried::name_of;
use crate::plugins::kept::record::record_of;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::running::mermaid::mermaid_forgotten;
use crate::plugins::running::setup::{self, Changed};
use crate::{Answer, Refusal, Session, held};

#[tauri::command]
pub fn plugin_remove(
    id: String,
    everywhere: Option<bool>,
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, crate::plugins::kept::approved::Approved>,
) -> Answer<()> {
    setup::main_or_its_own(&window, &id)?;
    let paths = held(&session).paths.clone();
    let record = record_of(&paths.plugins(), &id)?;
    // Still open in a frame, it could write its store again after the removal emptied it.
    approved.close(&record.id);
    if let Some(live) = app.try_state::<crate::plugins::running::frame::Live>() {
        live.close(&record.id);
    }
    // First, so one that cannot be told to the other computers changes nothing here.
    #[cfg(tisty_flag = "plugin_api_next")]
    if everywhere == Some(true) {
        // What another computer left meanwhile goes too.
        crate::session::caught_up(&session)?;
        data_shown::let_go(
            &mut held(&session),
            crate::plugins::kept::synced::whose(&record),
        )?;
    }
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    let _ = everywhere;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::kept::alarms::forget(&app, &record.id)
        .map_err(|_| Refusal::of("unwritable"))?;
    #[cfg(tisty_flag = "plugin_api_next")]
    mermaid_forgotten(&session, &record.id)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    let (texts, name) = (
        crate::plugins::kept::drafts::held_by(&paths, &record.id).unwrap_or_default(),
        name_of(&app, &session, &record),
    );
    removed(&paths, &record).map_err(|_| Refusal::of("unwritable"))?;
    #[cfg(tisty_flag = "plugin_api_next")]
    left::called(&paths, texts, &name);
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::kept::waiting::laid(&app);
    setup::tell(&app, window.label(), Changed::of(&id));
    setup::closed(&app, &id);
    Ok(())
}
