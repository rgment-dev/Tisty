use std::ptr::NonNull;
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel as answering};
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{
    NSEvent, NSEventMask, NSEventModifierFlags, NSEventType,
    NSWindowDidEnterFullScreenNotification, NSWindowDidExitFullScreenNotification,
};
use objc2_foundation::{NSNotification, NSNotificationCenter};
use tauri::menu::{AboutMetadata, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Manager, RunEvent, WebviewWindow, Wry};
use tisty_core::config::Closing;
use tisty_core::witness::{self, Fact, channel};

use super::pasting::asked_of_the_focus;
use crate::platform::{Current, Lifecycle};
use crate::to_window::ToWindow;
use crate::viewing::{
    Views, apart, docs_named, show, to_docs, told_of_edits, told_of_tasks, wanted,
};
use crate::{Session, held, worded};

/// Five seconds in all: longer than any work of a page that still runs.
const SILENT_LOOKS: u32 = 5;
const LOOKS_EVERY: Duration = Duration::from_secs(1);

/// Where the page draws the red button, from the window's top left corner: `WindowChrome.tsx`.
const RED_ACROSS: std::ops::RangeInclusive<f64> = 13.0..=25.0;
const RED_DOWN: std::ops::RangeInclusive<f64> = 12.0..=24.0;

impl Lifecycle for Current {
    fn started(&self, app: &AppHandle) {
        let locale = held(&app.state::<Mutex<Session>>()).locale.clone();
        app.on_menu_event(|app, event| menu_heard(app, &event));
        ways_out_watched(app);
        self.spoken(app, crate::native::lang(locale.as_deref()));
    }

    fn spoken(&self, app: &AppHandle, lang: &'static str) {
        if let Err(e) = menued(app, lang).and_then(|menu| app.set_menu(menu)) {
            witness::warn(
                channel::WINDOW,
                "the menu would not build",
                &[("why", Fact::Why(e.to_string()))],
            );
        }
    }

    /// tao hands the keyboard to a view of its own as a window enters or leaves full screen, and the page hears no more keys.
    #[allow(unsafe_code)]
    fn window_made(&self, window: &WebviewWindow) {
        let Ok(ours) = window.ns_window() else {
            return;
        };
        // SAFETY: Both names are constants of AppKit, there for as long as it runs.
        let settled = unsafe {
            [
                NSWindowDidEnterFullScreenNotification,
                NSWindowDidExitFullScreenNotification,
            ]
        };
        for told in settled {
            let page: tauri::Webview = window.as_ref().clone();
            let heard = RcBlock::new(move |_: NonNull<NSNotification>| {
                let _ = page.set_focus();
            });
            // SAFETY: Tauri gives the window that is open, and the block runs on the main thread, where AppKit posts it.
            let _ = unsafe {
                NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                    Some(told),
                    Some(&*ours.cast::<AnyObject>()),
                    None,
                    &heard,
                )
            };
        }
    }

    fn ran(&self, app: &AppHandle, event: &RunEvent) {
        if matches!(event, RunEvent::Reopen { .. }) {
            crate::tray::surface(app);
        }
        if let RunEvent::Opened { urls } = event {
            let links = urls.clone();
            apart(app, move |app| heard_links(app, &links));
        }
    }

    fn lowered(&self) {}
}

/// What an item of a Mac's menu bar asks: leaving, or a word the window hears.
fn menu_heard(app: &AppHandle, event: &MenuEvent) {
    if event.id() == "leave" {
        crate::desktop::parting(app);
    }
    if event.id() == "keeping" {
        crate::tray::surface(app);
        let _ = ToWindow::Keeping.to(app, "main");
    }
    if event.id() == "help" {
        let _ = ToWindow::Help.to(app, "main");
    }
    if event.id() == "whole" {
        let _ = ToWindow::Whole.to(app, "main");
    }
    if event.id() == "pastePlain" {
        let _ = ToWindow::PastePlainly.to(app, "main");
    }
    if event.id() == "chooseAll" {
        chosen_all(app);
    }
}

/// The page hears Cmd+Q before the menu does, and draws the red button itself: one that never yields loses both.
#[allow(unsafe_code)]
fn ways_out_watched(app: &AppHandle) {
    let app = app.clone();
    let seen = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
        let pressed = unsafe { event.as_ref() };
        match pressed.r#type() {
            NSEventType::KeyDown if quits(pressed) => parting_if_silent(&app),
            NSEventType::LeftMouseUp => closing_if_silent(&app, pressed),
            _ => {}
        }
        // Taken from the page, it would overtake the keys still in line, and the last words with them.
        event.as_ptr()
    });
    let watch = unsafe {
        NSEvent::addLocalMonitorForEventsMatchingMask_handler(
            NSEventMask::KeyDown | NSEventMask::LeftMouseUp,
            &seen,
        )
    };
    std::mem::forget(watch);
}

fn quits(pressed: &NSEvent) -> bool {
    let key = |said: Option<objc2::rc::Retained<objc2_foundation::NSString>>| {
        said.map(|said| said.to_string()).unwrap_or_default()
    };
    !pressed.isARepeat()
        && is_quit(
            pressed.modifierFlags(),
            &key(pressed.characters()),
            &key(pressed.charactersIgnoringModifiers()),
        )
}

// A keyboard that writes another alphabet says the letter of the shortcut in only one of the two.
fn is_quit(held: NSEventModifierFlags, said: &str, plain: &str) -> bool {
    let others =
        NSEventModifierFlags::Shift | NSEventModifierFlags::Control | NSEventModifierFlags::Option;
    held.contains(NSEventModifierFlags::Command)
        && !held.intersects(others)
        && [said, plain]
            .iter()
            .any(|key| key.eq_ignore_ascii_case("q"))
}

fn parting_if_silent(app: &AppHandle) {
    let windows = app.webview_windows();
    let focused = windows
        .values()
        .find(|one| one.is_focused().unwrap_or(false));
    if let Some(page) = focused.or_else(|| windows.get("main")) {
        when_silent(page, crate::desktop::parting);
    }
}

fn closing_if_silent(app: &AppHandle, freed: &NSEvent) {
    let Some(page) = app.get_webview_window("main") else {
        return;
    };
    if on_red_of(&page, freed) {
        let window = page.as_ref().window();
        when_silent(&page, move |app| {
            let (Some(perched), Some(session)) = (
                app.try_state::<crate::Perched>(),
                app.try_state::<Mutex<Session>>(),
            ) else {
                return;
            };
            let how = perched
                .0
                .then(|| crate::desktop::how_it_closes(&session))
                .flatten();
            // Whoever chose nothing would be asked by the page, and it hears nothing.
            crate::desktop::closed_as(&window, Some(how.unwrap_or(Closing::Quit)));
        });
    }
}

fn on_red_of(page: &WebviewWindow, freed: &NSEvent) -> bool {
    let Some(under) = MainThreadMarker::new().and_then(|here| freed.window(here)) else {
        return false;
    };
    let ours = page
        .ns_window()
        .is_ok_and(|ours| std::ptr::eq(ours.cast(), objc2::rc::Retained::as_ptr(&under)));
    let at = freed.locationInWindow();
    ours && on_red(at.x, under.frame().size.height - at.y)
}

fn on_red(across: f64, down: f64) -> bool {
    RED_ACROSS.contains(&across) && RED_DOWN.contains(&down)
}

fn when_silent(page: &WebviewWindow, then: impl FnOnce(&AppHandle) + Send + 'static) {
    let (answer, answers) = answering();
    let asked = page.eval_with_callback("1", move |_| {
        let _ = answer.send(());
    });
    if asked.is_err() {
        return;
    }
    let app = page.app_handle().clone();
    std::thread::spawn(move || {
        let reached = || {
            let (done, waiting) = answering::<()>();
            let sent = app.run_on_main_thread(move || drop(done));
            let _ = waiting.recv();
            sent.is_ok()
        };
        if silent(&answers, LOOKS_EVERY, reached) {
            then(&app);
        }
    });
}

// The answer comes by the main thread: a look that waited for it, as behind a system's dialog, starts the count over.
fn silent(answers: &Receiver<()>, every: Duration, mut reached: impl FnMut() -> bool) -> bool {
    let mut left = SILENT_LOOKS;
    while left > 0 {
        if answers.recv_timeout(every) != Err(RecvTimeoutError::Timeout) {
            return false;
        }
        let asked = Instant::now();
        if !reached() {
            return false;
        }
        left = if asked.elapsed() >= every {
            SILENT_LOOKS
        } else {
            left - 1
        };
    }
    true
}

/// Select All acts in the window that has the focus: by the page's own steps where it listens, as the system's elsewhere.
const CHOOSE_ALL: &str = include_str!("choose_all.js");

fn chosen_all(app: &AppHandle) {
    let focused = app
        .webview_windows()
        .into_values()
        .find(|one| one.is_focused().unwrap_or(false));
    if let Some(window) = focused {
        let app = app.clone();
        let _ = window.eval_with_callback(CHOOSE_ALL, move |said| {
            if left_to_webkit(&said) {
                chosen_by_webkit(&app);
            }
        });
    }
}

fn left_to_webkit(said: &str) -> bool {
    said == "true"
}

fn chosen_by_webkit(app: &AppHandle) {
    let sent = app.run_on_main_thread(|| asked_of_the_focus(sel!(selectAll:)));
    if let Err(e) = sent {
        witness::warn(
            channel::WINDOW,
            "the menu's select all never reached the plugin",
            &[("why", Fact::Why(e.to_string()))],
        );
    }
}

fn menued(app: &AppHandle, locale: &'static str) -> tauri::Result<Menu<Wry>> {
    let leave = MenuItem::with_id(app, "leave", worded(locale, "quit"), true, Some("Cmd+Q"))?;
    let keeping = MenuItem::with_id(
        app,
        "keeping",
        worded(locale, "settings"),
        true,
        Some("Cmd+,"),
    )?;
    let whole = MenuItem::with_id(
        app,
        "whole",
        worded(locale, "wholeDoc"),
        true,
        Some("Cmd+E"),
    )?;
    let app_menu = Submenu::with_items(
        app,
        "Tisty",
        true,
        &[
            &PredefinedMenuItem::about(app, None, Some(AboutMetadata::default()))?,
            &PredefinedMenuItem::separator(app)?,
            &keeping,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::show_all(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &leave,
        ],
    )?;
    let plain = MenuItem::with_id(
        app,
        "pastePlain",
        worded(locale, "pastePlain"),
        true,
        Some("Cmd+Alt+Shift+V"),
    )?;
    // Select All is the page's own: its line first, then the page, never the whole sheet at once.
    let choose_all = MenuItem::with_id(
        app,
        "chooseAll",
        worded(locale, "selectAll"),
        true,
        Some("Cmd+A"),
    )?;
    let edit = Submenu::with_items(
        app,
        worded(locale, "edit"),
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &plain,
            &choose_all,
            &PredefinedMenuItem::separator(app)?,
            &whole,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        worded(locale, "windowMenu"),
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::fullscreen(app, None)?,
            &PredefinedMenuItem::close_window(app, None)?,
        ],
    )?;
    let guide = MenuItem::with_id(app, "help", worded(locale, "helpGuide"), true, None::<&str>)?;
    let help = Submenu::with_items(app, worded(locale, "help"), true, &[&guide])?;
    Menu::with_items(app, &[&app_menu, &edit, &window, &help])
}

fn heard_links(app: &AppHandle, links: &[url::Url]) {
    let said: Vec<String> = std::iter::once(String::new())
        .chain(links.iter().map(|one| one.to_string()))
        .collect();
    let edits =
        told_of_edits(app, &said) | told_of_tasks(app, &said) | to_docs(app, docs_named(&said));
    let views = app.state::<Views>();
    let found = wanted(&said, None);
    if let Ok(mut held) = views.early.lock()
        && !views.ready.load(Ordering::SeqCst)
    {
        held.extend(found);
        return;
    }
    let any = !found.is_empty();
    show(app, found);
    if !any && !edits {
        witness::warn(
            channel::WINDOW,
            "a link Tisty was asked to open was not one it opens",
            &[],
        );
    }
}

#[cfg(test)]
#[path = "lifecycle_test.rs"]
mod tests;
