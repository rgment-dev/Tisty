use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

use tauri::Manager;
use tisty_core::pen::Pen;
use tisty_core::witness::{self, Fact, channel};
use tisty_core::{Event, Op};

use crate::Session;
use crate::plugins::running::capture::FROM as QUICK;
use crate::to_window::ToWindow;

const KEPT: &str = "captures-unfiled";
const TRIES: u32 = 10;
const BETWEEN: std::time::Duration = std::time::Duration::from_millis(50);

static LEAVING: AtomicBool = AtomicBool::new(false);
static RUN: LazyLock<ulid::Ulid> = LazyLock::new(ulid::Ulid::generate);

/// A capture refused while Tisty leaves: its window goes before anyone reads why, so it is filed at the next start.
/// Each in a file of its own, so one that cannot be read never takes the others with it.
#[derive(serde::Serialize, serde::Deserialize)]
struct Unfiled {
    /// The Tisty that kept it: while it runs, the window may still have the words.
    run: ulid::Ulid,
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

/// The person stayed. A field still has what it could not file, to be sent again; the quick capture loses its own as soon
/// as another window comes in front, so that one is filed now and its field starts over.
pub fn stayed<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    LEAVING.store(false, Ordering::SeqCst);
    crate::refused_leaving::who_stays();
    let app = app.clone();
    std::thread::spawn(move || {
        let Some(session) = app.try_state::<Mutex<Session>>() else {
            return;
        };
        let private = crate::held(&session).paths.private();
        if !private.join(KEPT).exists() {
            return;
        }
        back_in_their_fields(&private);
        for text in filed(&mut crate::held(&session)) {
            let _ = ToWindow::CaptureFiled(text).everywhere(&app);
        }
    });
}

pub fn leaving() -> bool {
    LEAVING.load(Ordering::SeqCst)
}

fn read(at: &Path) -> Option<Unfiled> {
    for left in (0..TRIES).rev() {
        match std::fs::read(at) {
            Ok(bytes) => return serde_json::from_slice(&bytes).ok(),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound || left == 0 => return None,
            Err(_) => std::thread::sleep(BETWEEN),
        }
    }
    None
}

fn kept(private: &Path) -> Vec<(PathBuf, Unfiled)> {
    let Ok(found) = std::fs::read_dir(private.join(KEPT)) else {
        return Vec::new();
    };
    let mut at: Vec<_> = found.flatten().map(|one| one.path()).collect();
    at.retain(|one| one.extension().is_some_and(|kind| kind == "json"));
    at.sort();
    at.into_iter()
        .filter_map(|at| {
            let one = read(&at);
            if one.is_none() {
                witness::warn(
                    channel::WINDOW,
                    "a capture kept on the way out could not be read, so it stays where it is",
                    &[("at", Fact::Path(at.clone()))],
                );
            }
            Some((at, one?))
        })
        .collect()
}

fn write(at: &Path, one: &Unfiled) -> bool {
    let wrote = serde_json::to_vec(one)
        .map_err(|why| why.to_string())
        .and_then(|bytes| {
            tisty_core::store::write_atomic(at, &bytes).map_err(|why| why.to_string())
        });
    let kept = wrote.is_ok();
    if let Err(why) = wrote {
        witness::error(
            channel::WINDOW,
            "a capture that could not be filed on the way out could not be kept either",
            &[("why", Fact::Why(why))],
        );
    }
    kept
}

// One left behind is only looked at again: its task is already there by its own id.
fn dropped(at: &Path) {
    let _ = std::fs::remove_file(at);
}

pub fn keep(private: &Path, window: &str, text: &str, ops: Vec<Op>) {
    sent(private, window, text);
    let _ = std::fs::create_dir_all(private.join(KEPT));
    let at = private
        .join(KEPT)
        .join(format!("{}.json", ulid::Ulid::generate()));
    let one = Unfiled {
        run: *RUN,
        window: window.to_owned(),
        text: text.trim().to_owned(),
        ops,
        refused: false,
    };
    if write(&at, &one) {
        crate::refused_leaving::kept();
    }
}

/// The same words sent again from the same window: what was kept of them before no longer counts.
pub fn sent(private: &Path, window: &str, text: &str) {
    for (at, one) in kept(private) {
        if one.run == *RUN && one.window == window && one.text == text.trim() {
            dropped(&at);
        }
    }
}

fn back_in_their_fields(private: &Path) {
    for (at, one) in kept(private) {
        if one.run == *RUN && one.window != QUICK {
            dropped(&at);
        }
    }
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
/// another Tisty opening at the same time files it twice. Says what it filed.
pub fn filed(session: &mut Session) -> Vec<String> {
    let mut done = Vec::new();
    let waiting = kept(&session.paths.private());
    if waiting.is_empty() {
        return done;
    }
    for (at, mut one) in waiting {
        let telling = session.state.telling(&one.ops);
        let wrote = session.store.telling_while(telling, |store| {
            store.write_unless(one.ops.clone(), |events| there_already(events, &one.ops))
        });
        let Err(why) = wrote else {
            dropped(&at);
            done.push(one.text);
            continue;
        };
        witness::warn(
            channel::WINDOW,
            "a capture kept on the way out could not be filed yet",
            &[("why", Fact::Why(why.to_string()))],
        );
        if !one.refused && !matches!(why, tisty_core::Error::AlreadyRunning) {
            one.refused = true;
            write(&at, &one);
        }
    }
    session.fell_behind();
    if session.reload().is_ok() {
        session.nudge.give();
    }
    done
}

fn asked(private: &Path) -> Option<String> {
    let all = kept(private);
    all.into_iter()
        .find(|(_, one)| one.refused)
        .map(|(_, one)| one.text)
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

fn let_go(private: &Path, text: &str) {
    let all = kept(private);
    if let Some((at, _)) = all.iter().find(|(_, one)| one.refused && one.text == text) {
        dropped(at);
    }
}

/// The person sent it again, or let it go.
#[tauri::command(async)]
pub fn capture_let_go(text: String) {
    if let Ok(paths) = tisty_core::Paths::resolve() {
        let_go(&paths.private(), &text);
    }
}

#[cfg(test)]
#[path = "unfiled_test.rs"]
mod tests;
