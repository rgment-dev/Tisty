use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rfd::{AsyncMessageDialog, MessageButtons, MessageDialogResult, MessageLevel};
use tauri::{AppHandle, Manager, Runtime};

use crate::plugins::kept::approved::Approved;
use crate::plugins::running::bundled::backs_at;
use crate::plugins::running::open::listed;
use crate::to_window::ToWindow;
use crate::viewing::{self, Shown, Views};
use crate::{Session, native};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leaving {
    Window,
    Tisty,
}

impl Leaving {
    const fn words(self, silent: bool) -> (&'static str, &'static str) {
        match (self, silent) {
            (Self::Window, false) => ("pluginUnsavedClose", "pluginUnsavedCloseYes"),
            (Self::Window, true) => ("pluginSilentClose", "pluginUnsavedCloseYes"),
            (Self::Tisty, false) => ("pluginUnsavedQuit", "pluginUnsavedQuitYes"),
            (Self::Tisty, true) => ("pluginSilentQuit", "pluginUnsavedQuitYes"),
        }
    }
}

/// What a page's frame has not said yet when its window leaves. A window with no page to answer is not here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LastWords {
    Unasked,
    Awaited { round: u64, leaving: Leaving },
    Saving { round: u64 },
    Told(Instant),
}

const ANSWERS_WITHIN: Duration = Duration::from_secs(2);
const KNOWN_WITHIN: Duration = Duration::from_millis(300);

fn drawn_by(views: &Views, label: &str) -> Option<String> {
    match viewing::shown_in(views, label) {
        Ok(Shown::Block(fenced)) => Some(fenced.plugin),
        _ => None,
    }
}

pub(crate) fn let_go(views: &Views, label: &str) {
    if let Ok(mut shown) = views.shown.lock() {
        shown.remove(label);
    }
    viewing::mark_unsaved(views, label, false);
}

/// Whether quitting was waiting for this window, which is now gone.
pub(crate) fn forgotten(views: &Views, label: &str) -> bool {
    asked(views, label);
    let Ok(mut held) = views.last_words.lock() else {
        return false;
    };
    matches!(
        held.remove(label),
        Some(
            LastWords::Saving { .. }
                | LastWords::Awaited {
                    leaving: Leaving::Tisty,
                    ..
                }
        )
    )
}

pub(crate) fn answers(views: &Views, label: &str) {
    if let Ok(mut held) = views.last_words.lock() {
        held.entry(label.to_owned()).or_insert(LastWords::Unasked);
    }
}

fn may_answer(views: &Views, label: &str) -> bool {
    views
        .last_words
        .lock()
        .is_ok_and(|held| held.contains_key(label))
}

fn is_asked(views: &Views, label: &str) -> bool {
    views
        .asking
        .lock()
        .is_ok_and(|held| held.contains_key(label))
}

fn told_just_now(views: &Views, label: &str) -> bool {
    views.last_words.lock().is_ok_and(|held| {
        matches!(held.get(label), Some(LastWords::Told(at)) if at.elapsed() < ANSWERS_WITHIN)
    })
}

/// The round to wait for, or none while one is already awaited.
fn awaits(views: &Views, label: &str, leaving: Leaving) -> Option<u64> {
    let mut held = views.last_words.lock().ok()?;
    if let Some(LastWords::Awaited { leaving: kept, .. }) = held.get_mut(label) {
        if leaving == Leaving::Tisty {
            *kept = leaving;
        }
        return None;
    }
    if let Some(LastWords::Saving { .. }) = held.get(label) {
        return None;
    }
    let round = views
        .made
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    held.insert(label.to_owned(), LastWords::Awaited { round, leaving });
    Some(round)
}

/// How the window was leaving, when that round is the one awaited.
fn ended(views: &Views, label: &str, round: u64) -> Option<Leaving> {
    let mut held = views.last_words.lock().ok()?;
    match held.get(label) {
        Some(LastWords::Awaited {
            round: kept,
            leaving,
        }) if *kept == round => {
            let leaving = *leaving;
            held.insert(label.to_owned(), LastWords::Told(Instant::now()));
            Some(leaving)
        }
        Some(LastWords::Saving { round: kept }) if *kept == round => {
            held.insert(label.to_owned(), LastWords::Told(Instant::now()));
            Some(Leaving::Tisty)
        }
        _ => None,
    }
}

/// What a piece's page says of its last words. Saving can wait for the session, and quitting waits with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PieceSays {
    Hears,
    Saving,
    Saved,
    Refused,
}

fn is_awaited(views: &Views, label: &str, round: u64) -> bool {
    views.last_words.lock().is_ok_and(
        |held| matches!(held.get(label), Some(LastWords::Awaited { round: kept, .. }) if *kept == round),
    )
}

fn saves(views: &Views, label: &str, round: u64) {
    if let Ok(mut held) = views.last_words.lock()
        && let Some(one) = held.get_mut(label)
        && matches!(one, LastWords::Awaited { round: kept, .. } if *kept == round)
    {
        *one = LastWords::Saving { round };
    }
}

fn nobody_awaited(views: &Views, pieces: &[String]) {
    if let Ok(mut held) = views.last_words.lock() {
        for label in pieces {
            if let Some(one @ (LastWords::Awaited { .. } | LastWords::Saving { .. })) =
                held.get_mut(label)
            {
                *one = LastWords::Unasked;
            }
        }
    }
}

fn pieces(views: &Views) -> Vec<String> {
    views.shown.lock().map_or_else(
        |_| Vec::new(),
        |shown| {
            shown
                .iter()
                .filter(|(_, one)| matches!(one, Shown::Piece { .. }))
                .map(|(label, _)| label.clone())
                .collect()
        },
    )
}

// Its page saves a moment after the last key, and closing it alone already saves first: only quitting has to ask.
fn piece_holds_back<R: Runtime>(app: &AppHandle<R>, views: &Views, label: &str) -> bool {
    let window = app.get_webview_window(label);
    let Some(window) = window.filter(|_| may_answer(views, label) && !told_just_now(views, label))
    else {
        return false;
    };
    let Some(round) = awaits(views, label, Leaving::Tisty) else {
        return true;
    };
    let _ = ToWindow::BlockLeaving(round).to(&window, label);
    let (app, label) = (app.clone(), label.to_owned());
    std::thread::spawn(move || {
        std::thread::sleep(ANSWERS_WITHIN);
        if is_awaited(&app.state::<Views>(), &label, round) {
            piece_heard(&app, &label, round, PieceSays::Saved);
        }
    });
    true
}

/// What was refused stays in sight with its reason, and so does Tisty: quitting again goes on.
pub(crate) fn piece_heard<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
    round: u64,
    says: PieceSays,
) {
    let views = app.state::<Views>();
    match says {
        PieceSays::Hears => answers(&views, label),
        PieceSays::Saving => saves(&views, label, round),
        PieceSays::Saved => {
            if ended(&views, label, round).is_some() {
                crate::desktop::parting(app);
            }
        }
        PieceSays::Refused => {
            if ended(&views, label, round).is_some() {
                nobody_awaited(&views, &pieces(&views));
                crate::unfiled::stayed(app);
            }
            if let Some(window) = app.get_webview_window(label) {
                viewing::brought(&window);
            }
        }
    }
}

/// What the person just wrote may still be on its way from the plugin's page, so its window hears it before it goes.
pub(crate) fn holds_back<R: Runtime>(app: &AppHandle<R>, label: &str, leaving: Leaving) -> bool {
    let views = app.state::<Views>();
    let Some(plugin) = drawn_by(&views, label) else {
        return false;
    };
    if viewing::is_unsaved(&views, label) || is_asked(&views, label) {
        return asks_first(app, label, plugin, leaving, false);
    }
    if !may_answer(&views, label) || told_just_now(&views, label) {
        return false;
    }
    let Some(window) = app.get_webview_window(label) else {
        let_go(&views, label);
        return false;
    };
    let Some(round) = awaits(&views, label, leaving) else {
        return true;
    };
    let _ = ToWindow::BlockLeaving(round).to(&window, label);
    let (app, label) = (app.clone(), label.to_owned());
    std::thread::spawn(move || {
        std::thread::sleep(ANSWERS_WITHIN);
        heard(&app, &label, round, false);
    });
    true
}

/// Quitting waits while a window holds what is not saved, and that window asks first.
pub(crate) fn any_holds_back<R: Runtime>(app: &AppHandle<R>) -> bool {
    let labels: Vec<String> = match app.state::<Views>().shown.lock() {
        Ok(shown) => shown.keys().cloned().collect(),
        Err(_) => return false,
    };
    let views = app.state::<Views>();
    // All at once: asked one after another, the first answer would be old before the last one came.
    let writing = pieces(&views)
        .iter()
        .filter(|label| piece_holds_back(app, &views, label))
        .count();
    if writing > 0 {
        return true;
    }
    labels
        .iter()
        .any(|label| holds_back(app, label, Leaving::Tisty))
}

/// The page said all it had, or never answered: then nobody knows, and the person is asked.
pub(crate) fn heard<R: Runtime>(app: &AppHandle<R>, label: &str, round: u64, answered: bool) {
    let views = app.state::<Views>();
    let Some(leaving) = ended(&views, label, round) else {
        return;
    };
    let Some(plugin) = drawn_by(&views, label) else {
        return;
    };
    let unsaved = viewing::is_unsaved(&views, label);
    if (unsaved || !answered) && asks_first(app, label, plugin, leaving, !unsaved) {
        return;
    }
    match leaving {
        Leaving::Window => closed(app, label),
        Leaving::Tisty => crate::desktop::parting(app),
    }
}

fn closed<R: Runtime>(app: &AppHandle<R>, label: &str) {
    let_go(&app.state::<Views>(), label);
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.destroy();
    }
}

fn asking(views: &Views, label: &str, leaving: Leaving) -> bool {
    views.asking.lock().is_ok_and(|mut held| {
        let Some(kept) = held.get_mut(label) else {
            held.insert(label.to_owned(), leaving);
            return true;
        };
        if leaving == Leaving::Tisty {
            *kept = leaving;
        }
        false
    })
}

pub(crate) fn asked(views: &Views, label: &str) -> Option<Leaving> {
    views.asking.lock().ok()?.remove(label)
}

fn asks_first<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
    plugin: String,
    leaving: Leaving,
    silent: bool,
) -> bool {
    let views = app.state::<Views>();
    let Some(window) = app.get_webview_window(label) else {
        let_go(&views, label);
        return false;
    };
    viewing::brought(&window);
    if !asking(&views, label, leaving) {
        return true;
    }
    let (here, label) = (app.clone(), label.to_owned());
    // A window closes on the thread that draws them all, and the plugin's name is read apart from it.
    std::thread::spawn(move || {
        let known = known_soon(&here.state::<Mutex<Session>>(), KNOWN_WITHIN);
        let lang = known
            .as_ref()
            .map_or_else(native::own_lang, |(lang, _)| *lang);
        let home = known.map(|(_, home)| home);
        let named = named_in(&here.state::<Approved>(), home.as_deref(), plugin, lang);
        let shown = here.clone();
        let _ = here.run_on_main_thread(move || {
            question(shown, &window, label, (leaving, silent), (lang, &named))
        });
    });
    true
}

/// The language and where the plugins are. A round can hold the session for minutes, and whoever closes a window is owed the question now.
fn known_soon(session: &Mutex<Session>, within: Duration) -> Option<(&'static str, PathBuf)> {
    let now = crate::unfinished::soon(session, within)?;
    Some((native::lang(now.locale.as_deref()), now.paths.plugins()))
}

fn named_in(approved: &Approved, home: Option<&Path>, plugin: String, lang: &str) -> String {
    home.and_then(|home| {
        let all = listed(home, &backs_at(home));
        let (_, open) = all.into_iter().find(|(_, one)| one.id == plugin)?;
        Some(open.named_in(lang).to_owned())
    })
    .or_else(|| Some(approved.record(&plugin)?.name))
    .unwrap_or(plugin)
}

fn question<R: Runtime>(
    here: AppHandle<R>,
    window: &tauri::WebviewWindow<R>,
    label: String,
    (leaving, silent): (Leaving, bool),
    (lang, named): (&'static str, &str),
) {
    let (question, yes) = leaving.words(silent);
    let leave = native::text(lang, yes);
    let chosen = AsyncMessageDialog::new()
        .set_title("Tisty")
        .set_description(native::with(lang, question, &[("name", named)]))
        .set_level(MessageLevel::Warning)
        .set_buttons(choices(native::text(lang, "pluginUnsavedStay"), leave))
        .set_parent(window)
        .show();
    std::thread::spawn(move || {
        let chosen = tauri::async_runtime::block_on(chosen);
        answered(&here, &label, leaves(&chosen, leave), silent);
    });
}

// Enter presses the first one on every system.
fn choices(stay: &str, leave: &str) -> MessageButtons {
    MessageButtons::OkCancelCustom(stay.to_owned(), leave.to_owned())
}

// Escape, or closing the question, comes back as `Cancel`: only the button pressed says its words.
fn leaves(chosen: &MessageDialogResult, leave: &str) -> bool {
    matches!(chosen, MessageDialogResult::Custom(words) if words == leave)
}

// A page that never answered told nobody what was not saved, so what is held for it stays.
fn answered<R: Runtime>(app: &AppHandle<R>, label: &str, leaves: bool, silent: bool) {
    let views = app.state::<Views>();
    let leaving = asked(&views, label);
    if !leaves {
        crate::unfiled::stayed(app);
        return;
    }
    crate::UNFINISHED.let_go(label);
    #[cfg(tisty_flag = "plugin_api_next")]
    if !silent {
        crate::plugin_next::drafts::left_unsaved(app, label);
    }
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    let _ = silent;
    closed(app, label);
    if leaving == Some(Leaving::Tisty) {
        crate::desktop::parting(app);
    }
}

#[cfg(test)]
#[path = "plugin_unsaved_test.rs"]
mod tests;
