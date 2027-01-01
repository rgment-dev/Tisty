use tauri::AppHandle;
use tisty_core::Paths;
use tisty_core::api::documents::awaiting::Shelf;
use tisty_core::witness::{self, Fact, channel};
use tisty_plugin::record::Installed;
use tisty_plugin::watching::REVIEWS;

use super::synced::whose;
use super::watches;
use crate::Session;

/// Says to every page that watches what waits that it is no longer as it was: more than one plugin may see the same.
pub(crate) fn moved(app: &AppHandle) {
    watches::moved(app, REVIEWS, None);
}

/// Tisty laid something to wait for the person, or took it back, with no window asking.
pub(crate) fn laid(app: &AppHandle) {
    let _ = crate::to_window::ToWindow::Reviews.to(app, "main");
    moved(app);
}

/// Takes out what waits about something deleted for good, and how the old ones ended when nobody asked.
pub(crate) fn swept(now: &Session) {
    let erased = |id| now.state.is_erased(id);
    if let Err(why) = Shelf::of(&now.paths).swept(jiff::Timestamp::now(), erased) {
        witness::warn(
            channel::STORE,
            "what no longer waits for the person could not be taken out",
            &[("why", Fact::Why(why.to_string()))],
        );
    }
}

/// What it proposed stays for the person to leave, and none of it is of whoever comes under its id.
pub(crate) fn left(paths: &Paths, record: &Installed) -> std::io::Result<()> {
    let shelf = Shelf::of(paths);
    shelf
        .left_by(&whose(record))
        .map(|_| ())
        .map_err(std::io::Error::other)
}

/// Taken out as the plugin goes: another under its id would answer for what it never asked.
pub(crate) fn go_with(paths: &Paths, record: &Installed) -> std::io::Result<()> {
    let went = Shelf::of(paths).calls_go(&whose(record));
    went.map(|_| ()).map_err(std::io::Error::other)
}
