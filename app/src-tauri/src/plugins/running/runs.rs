//! What the scripts of plugins are running now, as the window lists it.

use crate::Answer;
use crate::plugins::kept::from_window::only;
use crate::plugins::kept::runs::{Going, Runs, TOLD_IN};

#[tauri::command]
pub fn plugin_runs(
    window: tauri::WebviewWindow,
    runs: tauri::State<'_, Runs>,
) -> Answer<Vec<Going>> {
    only(&window, TOLD_IN)?;
    Ok(runs.now())
}

#[tauri::command]
pub fn plugin_run_stop(
    window: tauri::WebviewWindow,
    runs: tauri::State<'_, Runs>,
    run: String,
) -> Answer<()> {
    only(&window, TOLD_IN)?;
    runs.stop(&run);
    Ok(())
}
