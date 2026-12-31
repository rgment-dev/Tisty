use std::sync::Mutex;

use tisty_core::config::COMMUNITY_PLUGINS;

use crate::platform::{Current, PluginFrames};
use crate::viewing::plugin_setup::{self, Changed};
use crate::{Answer, Refusal, Session, held};

#[tauri::command]
pub fn plugins_community(
    on: bool,
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, crate::plugins::kept::approved::Approved>,
) -> Answer<Vec<String>> {
    use tauri::Manager;
    let live = app.try_state::<crate::plugins::running::frame::Live>();
    let closed = community_turned(on, &session, &approved, live.as_deref())?;
    plugin_setup::tell(&app, window.label(), Changed::all());
    Ok(closed)
}

// Turned off, they stop now and not at the next start: what comes back names the ones whose frames the window drops.
pub(crate) fn community_turned(
    on: bool,
    session: &Mutex<Session>,
    approved: &crate::plugins::kept::approved::Approved,
    live: Option<&crate::plugins::running::frame::Live>,
) -> Answer<Vec<String>> {
    if on && !COMMUNITY_PLUGINS {
        return Err(Refusal::of("communityOff"));
    }
    if on && !Current.frames_kept_off_the_network() {
        return Err(Refusal::of("communityNeedsNewerMac"));
    }
    // Held throughout, so a list being opened meanwhile never brings one back.
    let mut now = held(session);
    now.keep(|config| config.plugins_community = Some(on))?;
    if on {
        return Ok(Vec::new());
    }
    let closed = approved.close_community();
    if let Some(live) = live {
        for id in &closed {
            live.close(id);
        }
    }
    Ok(closed)
}
