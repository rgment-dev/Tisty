use std::sync::Mutex;

use tauri::Manager;
use tisty_plugin::record::Installed;

use crate::viewing::{self, Shown, Views};
use crate::{Answer, Refusal, Session, held};

pub const MAIN: &str = "main";

pub(crate) fn only(window: &tauri::WebviewWindow, label: &str) -> Answer<()> {
    match window.label() == label {
        true => Ok(()),
        false => Err(Refusal::of("notAllowed")),
    }
}

pub fn only_main(window: &tauri::WebviewWindow) -> Answer<()> {
    only(window, MAIN)
}

fn setup_in(views: &Views, label: &str) -> Option<String> {
    match viewing::shown_in(views, label) {
        Ok(Shown::Plugin { id, .. }) => Some(id),
        _ => None,
    }
}

fn may(views: &Views, label: &str, plugin: Option<&str>) -> bool {
    label == MAIN || plugin.is_some_and(|id| setup_in(views, label).as_deref() == Some(id))
}

pub fn opens(views: &Views, label: &str, plugin: &str) -> bool {
    label == MAIN
        || matches!(
            viewing::shown_in(views, label),
            Ok(Shown::Block(fenced)) if fenced.plugin == plugin
        )
}

pub fn main_or_its_blocks(window: &tauri::WebviewWindow, plugin: &str) -> Answer<()> {
    opens(&window.state::<Views>(), window.label(), plugin)
        .then_some(())
        .ok_or_else(|| Refusal::of("notAllowed"))
}

pub fn main_or_its_own(window: &tauri::WebviewWindow, plugin: &str) -> Answer<()> {
    judged(&window.state::<Views>(), window.label(), Some(plugin))
}

pub fn main_or_any_setup(window: &tauri::WebviewWindow) -> Answer<()> {
    let own = setup_in(&window.state::<Views>(), window.label());
    judged(&window.state::<Views>(), window.label(), own.as_deref())
}

pub fn judged(views: &Views, label: &str, plugin: Option<&str>) -> Answer<()> {
    may(views, label, plugin)
        .then_some(())
        .ok_or_else(|| Refusal::of("notAllowed"))
}

/// What the person approved of it, whether it is open or not.
pub(crate) fn record_of(session: &Mutex<Session>, id: &str) -> Answer<Installed> {
    let plugins = held(session).paths.plugins();
    tisty_plugin::approved::record(&plugins, id).ok_or_else(|| Refusal::of("gone"))
}
