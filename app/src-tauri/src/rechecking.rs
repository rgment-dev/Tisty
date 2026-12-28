use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use tauri::Manager;
use tisty_core::Paths;
use tisty_core::store::{History, looked_over};

const ONCE_OPEN: Duration = Duration::from_secs(60);
const LOOKED_AGAIN: Duration = Duration::from_secs(60 * 60);
const BETWEEN_READINGS: Duration = Duration::from_secs(5);
const UNTIL_NOBODY_IS_HERE: Duration = Duration::from_secs(30);
const A_DAY: i64 = 24 * 60 * 60;

/// What was found damaged with Tisty open, for whoever leaves it to shut the door on it.
#[derive(Default)]
pub(crate) struct Damaged(OnceLock<Paths>);

impl Damaged {
    /// Without its cache the next opening reads the history itself, and says what is wrong with it.
    pub(crate) fn shut(&self) -> bool {
        let Some(paths) = self.0.get() else {
            return false;
        };
        // It may have been mended since, and whoever quits then only wants to leave.
        if looked_over(&paths.store(), || {}) != History::Damaged {
            return false;
        }
        let _ = tisty_core::cache::discard(paths.cache());
        // Said as read, so a cache that would not go never has Tisty leaving again and again.
        read_on(paths, now());
        true
    }
}

/// Opening trusts the cache, which knows each file by its length. Once a day the history itself is read,
/// with Tisty already open, to find a line that no longer reads.
pub(crate) fn keep_reading(app: tauri::AppHandle, paths: Paths) {
    std::thread::spawn(move || {
        std::thread::sleep(ONCE_OPEN);
        while !damaged_today(&paths, now(), || std::thread::sleep(BETWEEN_READINGS)) {
            std::thread::sleep(LOOKED_AGAIN);
        }
        let _ = app.state::<Damaged>().0.set(paths);
        while !nobody_is_here(&app) {
            std::thread::sleep(UNTIL_NOBODY_IS_HERE);
        }
        let leaving = app.clone();
        let _ = app.run_on_main_thread(move || crate::desktop::parting(&leaving));
    });
}

fn damaged_today(paths: &Paths, now: i64, pause: impl FnOnce()) -> bool {
    if !due(last_read(paths), now) {
        return false;
    }
    let looked = looked_over(&paths.store(), pause);
    if looked == History::Whole {
        read_on(paths, now);
    }
    looked == History::Damaged
}

// A clock set back leaves the last reading in the future, which counts for nothing.
fn due(last: Option<i64>, now: i64) -> bool {
    last.is_none_or(|last| !(0..A_DAY).contains(&(now - last)))
}

fn kept(paths: &Paths) -> PathBuf {
    paths.cache().join("read-whole")
}

fn last_read(paths: &Paths) -> Option<i64> {
    std::fs::read_to_string(kept(paths)).ok()?.parse().ok()
}

fn read_on(paths: &Paths, now: i64) {
    let _ = tisty_core::store::write_atomic(&kept(paths), now.to_string().as_bytes());
}

fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}

// Tisty never closes under somebody's hands, nor in the middle of a round, a move or a change of key.
fn nobody_is_here(app: &tauri::AppHandle) -> bool {
    let looked_at = app
        .webview_windows()
        .values()
        .any(|one| one.is_focused().unwrap_or(false));
    !looked_at
        && !app.state::<crate::sealing::Turns>().moving()
        && app.state::<crate::OneAtATime>().claim().is_some()
}

#[cfg(test)]
#[path = "rechecking_test.rs"]
mod tests;
