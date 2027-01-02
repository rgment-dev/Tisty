use serde_json::Value;
use tauri::AppHandle;
use tisty_plugin::family::Door;

use super::writing::HandAt;
use crate::plugins::Pass;

/// One call of the next minor, let in already: the plugin holds what opens it. What it reaches is for whoever answers to judge.
pub struct Called<'a> {
    pub app: &'a AppHandle,
    /// The window it came from.
    pub label: &'a str,
    pub pass: &'a Pass,
    pub door: &'static Door,
    pub args: &'a Value,
    /// The page of that window, one from another of the same plugin.
    pub page: Option<&'a str>,
    /// Where the person was pressing or typing right then, if they were.
    pub hand: Option<&'a HandAt>,
    /// Whether the person did it right before, in a call whose family in the window asks for it. Nobody but the window says it.
    pub pressed: bool,
    /// Whether it is to end: the plugin gave it up, or the person took something back. Whoever waits or writes asks it right before.
    pub stopped: &'a dyn Fn() -> bool,
    /// Said with `true` when it begins to wait on the person, and with `false` once it no longer does.
    pub asking: &'a dyn Fn(bool),
}
