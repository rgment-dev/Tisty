use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use tauri::Manager;
use tisty_core::pen::Pen;
use tisty_core::witness::{self, Fact, channel};
use tisty_core::{Event, Op};

use crate::Session;

const KEPT: &str = "captures-unfiled.json";

static LEAVING: AtomicBool = AtomicBool::new(false);
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// A capture refused while Tisty leaves: its window goes before anyone reads why, so it is filed at the next start.
#[derive(serde::Serialize, serde::Deserialize)]
struct Unfiled {
    window: String,
    text: String,
    ops: Vec<Op>,
    /// Refused again at a start, and not for a store that was busy: the person is asked instead.
    #[serde(default)]
    refused: bool,
}

pub fn leaves() {
    LEAVING.store(true, Ordering::SeqCst);
}

/// The person stayed: what the main window still has in its field is theirs to send again, and the rest is filed now.
pub fn stayed<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    LEAVING.store(false, Ordering::SeqCst);
    let app = app.clone();
    std::thread::spawn(move || {
        let Some(session) = app.try_state::<Mutex<Session>>() else {
            return;
        };
        let private = crate::held(&session).paths.private();
        if at(&private).exists() {
            back_in(&private, "main");
            filed(&mut crate::held(&session));
        }
    });
}

pub fn leaving() -> bool {
    LEAVING.load(Ordering::SeqCst)
}

fn at(private: &Path) -> PathBuf {
    private.join(KEPT)
}

fn read(private: &Path) -> Vec<Unfiled> {
    std::fs::read(at(private))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn write(private: &Path, all: &[Unfiled]) -> Result<(), String> {
    if all.is_empty() {
        return match std::fs::remove_file(at(private)) {
            Err(why) if why.kind() != std::io::ErrorKind::NotFound => Err(why.to_string()),
            _ => Ok(()),
        };
    }
    let bytes = serde_json::to_vec(all).map_err(|why| why.to_string())?;
    std::fs::create_dir_all(private).map_err(|why| why.to_string())?;
    tisty_core::store::write_atomic(&at(private), &bytes).map_err(|why| why.to_string())
}

fn changed(private: &Path, change: impl FnOnce(&mut Vec<Unfiled>)) {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let mut all = read(private);
    change(&mut all);
    if let Err(why) = write(private, &all) {
        witness::error(
            channel::WINDOW,
            "a capture that could not be filed on the way out could not be kept either",
            &[("why", Fact::Why(why))],
        );
    }
}

pub fn keep(private: &Path, window: &str, text: &str, ops: Vec<Op>) {
    changed(private, |all| {
        all.push(Unfiled {
            window: window.to_owned(),
            text: text.trim().to_owned(),
            ops,
            refused: false,
        });
    });
}

fn back_in(private: &Path, window: &str) {
    changed(private, |all| all.retain(|one| one.window != window));
}

fn there_already(events: &[Event], ops: &[Op]) -> bool {
    let added = |op: &Op| match op {
        Op::TaskAdd { id, .. } => Some(*id),
        _ => None,
    };
    let ours: Vec<_> = ops.iter().filter_map(added).collect();
    events
        .iter()
        .filter_map(|one| added(&one.op))
        .any(|id| ours.contains(&id))
}

/// Once at each start, before anything is asked. Judged with the store held, so neither a write whose answer was lost nor
/// another Tisty opening at the same time files it twice.
pub fn filed(session: &mut Session) {
    let private = session.paths.private();
    if !at(&private).exists() {
        return;
    }
    changed(&private, |all| {
        all.retain_mut(|one| {
            let ours = one.ops.clone();
            let why = match session
                .store
                .write_unless(one.ops.clone(), |events| there_already(events, &ours))
            {
                Ok(_) => return false,
                Err(why) => why,
            };
            one.refused |= !matches!(why, tisty_core::Error::AlreadyRunning);
            witness::warn(
                channel::WINDOW,
                "a capture kept on the way out could not be filed yet",
                &[("why", Fact::Why(why.to_string()))],
            );
            true
        });
    });
    let _ = session.reload();
}

fn asked(private: &Path) -> Option<String> {
    let all = read(private);
    all.into_iter().find(|one| one.refused).map(|one| one.text)
}

/// The quick capture opens with it, under the words that say it was not saved.
pub fn shown<R: tauri::Runtime>(app: &tauri::AppHandle<R>, private: &Path) {
    if asked(private).is_some() {
        crate::tray::sow(app, None);
    }
}

#[tauri::command(async)]
pub fn capture_left() -> Option<String> {
    asked(&tisty_core::Paths::resolve().ok()?.private())
}

/// The person sent it again, or let it go.
#[tauri::command(async)]
pub fn capture_let_go(text: String) {
    if let Ok(paths) = tisty_core::Paths::resolve() {
        changed(&paths.private(), |all| {
            all.retain(|one| !(one.refused && one.text == text));
        });
    }
}

#[cfg(test)]
#[path = "unfiled_test.rs"]
mod tests;
