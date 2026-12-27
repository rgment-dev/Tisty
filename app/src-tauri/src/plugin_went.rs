use std::path::Path;

use tisty_plugin::approved;
use tisty_plugin::bundled::Prints;

use crate::platform::{Current, PluginFrames};

pub const AGENTS: &str = "agents";

/// Where no frame is held apart from the window no plugin opens, and none counts as gone.
pub fn plugins_run_here() -> bool {
    Current.frames_held_apart()
}

/// Asked by the window where one is shut, so it never offers to try again what cannot run on this computer.
#[tauri::command]
pub fn plugins_run() -> bool {
    plugins_run_here()
}

/// The person turned this official off or removed it, so what is its own goes with it. One that Tisty stopped,
/// paused or cannot run did not go: the window says so in its place, with a way back.
pub fn went(plugins: &Path, id: &str) -> bool {
    went_where(plugins_run_here(), plugins, id)
}

fn went_where(plugins_run: bool, plugins: &Path, id: &str) -> bool {
    plugins_run && approved::went(plugins, id)
}

/// The officials that went, for the window to leave out what is their own.
#[tauri::command(async)]
pub fn officials_went(
    session: tauri::State<'_, std::sync::Mutex<crate::Session>>,
) -> Vec<&'static str> {
    let plugins = crate::held(&session).paths.plugins();
    all_that_went(&plugins)
}

fn all_that_went(plugins: &Path) -> Vec<&'static str> {
    crate::plugin_bundled::OFFICIALS
        .into_iter()
        .filter(|id| went(plugins, id))
        .collect()
}

/// The officials this copy of Tisty carries and the person kept on: those the welcome tells of, and those a start
/// puts back.
#[tauri::command(async)]
pub fn officials_carried(
    session: tauri::State<'_, std::sync::Mutex<crate::Session>>,
) -> Vec<&'static str> {
    let plugins = crate::held(&session).paths.plugins();
    carried_and_kept(crate::plugin_bundled::backed_by(), &plugins)
}

fn carried_and_kept(prints: Prints<'_>, plugins: &Path) -> Vec<&'static str> {
    crate::plugin_bundled::OFFICIALS
        .into_iter()
        .filter(|id| prints.iter().any(|(carried, _)| carried == id))
        .filter(|id| !approved::went(plugins, id))
        .collect()
}

#[cfg(test)]
#[path = "plugin_went_test.rs"]
mod tests;
