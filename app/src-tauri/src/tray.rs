use std::sync::{Mutex, PoisonError};

use tauri::{
    AppHandle, Manager, Runtime,
    menu::{Menu, MenuItem},
    tray::{TrayIcon, TrayIconBuilder, TrayIconEvent},
};
use tisty_core::witness::{self, Fact, channel};

use crate::platform::{Current, QuickWindow, Sight, Tray};
use crate::quick_keys::Door;
use crate::to_window::ToWindow;

pub(crate) fn kept<T, E: std::fmt::Display>(what: Result<T, E>, said: &'static str) -> Option<T> {
    match what {
        Ok(one) => Some(one),
        Err(why) => {
            witness::warn(
                channel::WINDOW,
                said,
                &[("why", Fact::Why(why.to_string()))],
            );
            None
        }
    }
}

pub struct Said<R: Runtime>(pub Mutex<Vec<MenuItem<R>>>);

pub struct Words {
    pub show: String,
    pub capture: String,
    pub quit: String,
}

pub fn raise<R: Runtime>(app: &AppHandle<R>, words: &Words) -> Option<TrayIcon<R>> {
    let item = "a tray menu item was refused";
    let show = kept(
        MenuItem::with_id(app, "show", &words.show, true, None::<&str>),
        item,
    )?;
    let capture = kept(
        MenuItem::with_id(app, "capture", &words.capture, true, None::<&str>),
        item,
    )?;
    let quit = kept(
        MenuItem::with_id(app, "quit", &words.quit, true, None::<&str>),
        item,
    )?;
    let menu = kept(
        Menu::with_items(app, &[&capture, &show, &quit]),
        "the tray menu was refused",
    )?;

    let building = TrayIconBuilder::with_id("tisty")
        .icon(Current.art(Current.dark_bar())?)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "capture" => quicken(app, &Door::Task),
            "show" => surface(app),
            "quit" => crate::desktop::parting(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: tauri::tray::MouseButton::Left,
                button_state: tauri::tray::MouseButtonState::Up,
                ..
            } = event
            {
                surface(tray.app_handle());
            }
        });
    let tray = kept(building.build(app), "the tray would not build")?;

    Current.dressed(&tray);

    app.manage(Said(Mutex::new(vec![capture, show, quit])));

    Some(tray)
}

pub fn reword<R: Runtime>(app: &AppHandle<R>, words: &Words) {
    let Some(items) = app.try_state::<Said<R>>() else {
        return;
    };
    let Ok(items) = items.0.lock() else {
        return;
    };
    for (item, text) in items.iter().zip([&words.capture, &words.show, &words.quit]) {
        let _ = item.set_text(text);
    }
}

pub fn repaint<R: Runtime>(app: &AppHandle<R>) {
    if let Some(tray) = app.tray_by_id("tisty")
        && let Some(icon) = Current.art(Current.dark_bar())
    {
        let _ = tray.set_icon(Some(icon));
        Current.dressed(&tray);
    }
}

/// What the quick window was last opened for: it asks each time it is in front, as the event that says so can be missed.
#[derive(Default)]
pub struct Asked {
    last: Mutex<Option<Opening>>,
    page: Mutex<Page>,
}

#[derive(Default, PartialEq, Eq)]
enum Page {
    #[default]
    Loading,
    /// Loading, with somebody waiting for it.
    Awaited,
    Ready,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Opening {
    door: String,
    priority: Option<String>,
}

impl Asked {
    fn keep(&self, door: &Door, priority: Option<String>) {
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = Some(Opening {
            door: door.named(),
            priority,
        });
    }

    fn last(&self) -> Option<Opening> {
        self.last
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    // Shown before its page can take a letter, the window would lose all that is typed until then.
    fn takes_words(&self) -> bool {
        let mut page = self.page.lock().unwrap_or_else(PoisonError::into_inner);
        if *page == Page::Ready {
            return true;
        }
        *page = Page::Awaited;
        false
    }

    fn is_ready(&self) -> bool {
        let mut page = self.page.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut *page, Page::Ready) == Page::Awaited
    }
}

/// The page of the quick window can take what is typed: it comes in front if it was asked for meanwhile.
#[tauri::command]
pub fn quick_ready(app: tauri::AppHandle, asked: tauri::State<'_, Asked>) {
    if asked.is_ready()
        && let Some(window) = app.get_webview_window("quick")
    {
        Current.bring(&window);
    }
}

#[tauri::command]
pub fn quick_asked(asked: tauri::State<'_, Asked>) -> Option<Opening> {
    asked.last()
}

pub fn quicken<R: Runtime>(app: &AppHandle<R>, door: &Door) {
    if let Door::Mode(mode) = door
        && !crate::plugins::running::capture::may_take(app, mode)
    {
        return;
    }
    let Some(window) = app.get_webview_window("quick") else {
        return;
    };
    let asked = app.state::<Asked>();
    asked.keep(door, None);
    if !asked.takes_words() {
        return;
    }
    let again = window.is_visible().unwrap_or(false);
    if !again {
        Current.bring(&window);
    }
    let _ = ToWindow::Door {
        door: door.named(),
        again,
    }
    .everywhere(&window);
}

pub fn sow<R: Runtime>(app: &AppHandle<R>, priority: Option<String>) {
    let Some(window) = app.get_webview_window("quick") else {
        return;
    };
    let asked = app.state::<Asked>();
    asked.keep(&Door::Task, priority.clone());
    if !asked.takes_words() {
        return;
    }
    Current.bring(&window);
    let _ = ToWindow::Sow(priority).everywhere(&window);
}

/// Hiding the window alone leaves WebView2 drawing for nobody; the webview itself has to be told.
pub fn tuck<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("quick") {
        Current.tuck(&window);
    }
}

pub fn withdraw<R: Runtime>(window: &tauri::Window<R>) {
    let _ = ToWindow::Withdrawn.everywhere(window);
    let _ = window.hide();
    if window.label() == "main" {
        Current.page_seen(window.app_handle(), false);
    }
    crate::waking::returns(false);
    Current.undock_unless_seen(window.app_handle(), window.label());
}

pub fn surface<R: Runtime>(app: &AppHandle<R>) {
    // While the store moves or its history is read no session stands behind the main window, so the notice of it shows.
    let label = match app.try_state::<crate::Perched>() {
        Some(_) => "main",
        None => {
            app.state::<crate::starting::Starting>().call();
            "moving"
        }
    };
    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    Current.docked(app, true);
    if label == "main" {
        Current.page_seen(app, true);
    }
    let _ = window.show();
    crate::waking::returns(true);
    let _ = window.unminimize();
    let _ = window.set_focus();
}

#[cfg(test)]
mod tests {
    use super::{Asked, Door};

    fn body(here: &'static str, way: &str) -> &'static str {
        here.split(way)
            .nth(1)
            .and_then(|rest| {
                rest.split(
                    "
}",
                )
                .next()
            })
            .unwrap_or_default()
    }

    #[test]
    fn the_quick_window_waits_for_its_page_and_comes_once_for_whoever_asked() {
        let asked = Asked::default();
        assert!(!asked.takes_words());
        assert!(!asked.takes_words());
        assert!(asked.is_ready());
        assert!(asked.takes_words());
        assert!(!asked.is_ready());

        let unasked = Asked::default();
        assert!(!unasked.is_ready());
        assert!(unasked.takes_words());
    }

    #[test]
    fn both_ways_the_window_goes_keep_windows_told() {
        let here = include_str!("tray.rs");
        for (way, told) in [
            ("pub fn withdraw", "returns(false)"),
            ("pub fn surface", "returns(true)"),
        ] {
            assert!(body(here, way).contains(told), "{way}");
        }
    }

    #[test]
    fn the_page_leaves_after_its_window_and_comes_back_before_it() {
        let here = include_str!("tray.rs");
        let gone = body(here, "pub fn withdraw");
        let (hidden, told) = (
            gone.find("window.hide()"),
            gone.find("Current.page_seen(window.app_handle(), false)"),
        );
        assert!(hidden.is_some() && hidden < told, "withdraw");

        let back = body(here, "pub fn surface");
        let (told, shown) = (
            back.find("Current.page_seen(app, true)"),
            back.find("window.show()"),
        );
        assert!(told.is_some() && told < shown, "surface");
    }

    #[test]
    fn a_window_the_system_resizes_has_its_page_follow() {
        let heard = body(include_str!("lib.rs"), "fn window_event");
        let (sized, followed) = (
            heard.find("WindowEvent::Resized(_)"),
            heard.find("Current.page_follows(window)"),
        );
        assert!(sized.is_some() && sized < followed);
    }

    #[test]
    fn a_window_that_starts_hidden_has_its_page_told_before_any_showing() {
        let started = body(include_str!("lib.rs"), "Current.proofread(&window);");
        let (told, shown) = (
            started.find("Current.page_seen(app, seen)"),
            started.find("window.show()"),
        );
        assert!(told.is_some() && told < shown);
    }

    #[test]
    fn the_last_thing_the_window_was_opened_for_is_told_as_often_as_it_asks() {
        let asked = Asked::default();
        assert_eq!(asked.last(), None);

        asked.keep(&Door::Task, Some("do".to_owned()));
        assert_eq!(asked.last().unwrap().priority.as_deref(), Some("do"));

        asked.keep(&Door::Mode("notebook/jot".to_owned()), None);
        for _ in 0..2 {
            let last = asked.last().unwrap();
            assert_eq!(last.door, "plugin:notebook/jot");
            assert_eq!(last.priority, None);
        }
    }
}
