use tauri::{AppHandle, Runtime};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::quick_keys::Door;

/// The shortcut that opens the quick window. Choosing between what was asked and what is free stays common.
pub trait GlobalShortcut {
    /// Whether the task door also offers Ctrl+Alt+Space, second in line.
    const OFFERS_ALT_SPACE: bool;

    /// A task and a mode of a plugin never offer the same combination; every mode offers the same ones.
    fn offered(&self, door: &Door) -> Vec<(&'static str, Shortcut)> {
        let control_shift = Some(Modifiers::CONTROL | Modifiers::SHIFT);
        let control_alt = Some(Modifiers::CONTROL | Modifiers::ALT);
        match door {
            Door::Task => {
                let mut keys = vec![(
                    "Ctrl+Shift+Space",
                    Shortcut::new(control_shift, Code::Space),
                )];
                if Self::OFFERS_ALT_SPACE {
                    keys.push(("Ctrl+Alt+Space", Shortcut::new(control_alt, Code::Space)));
                }
                keys.push(("Ctrl+Shift+T", Shortcut::new(control_shift, Code::KeyT)));
                keys
            }
            Door::Mode(_) => vec![
                ("Ctrl+Alt+I", Shortcut::new(control_alt, Code::KeyI)),
                ("Ctrl+Alt+N", Shortcut::new(control_alt, Code::KeyN)),
                ("Ctrl+Shift+I", Shortcut::new(control_shift, Code::KeyI)),
                ("Ctrl+Alt+J", Shortcut::new(control_alt, Code::KeyJ)),
                ("Ctrl+Alt+K", Shortcut::new(control_alt, Code::KeyK)),
                ("Ctrl+Alt+H", Shortcut::new(control_alt, Code::KeyH)),
                ("Ctrl+Alt+G", Shortcut::new(control_alt, Code::KeyG)),
                ("Ctrl+Alt+B", Shortcut::new(control_alt, Code::KeyB)),
                ("Ctrl+Alt+Y", Shortcut::new(control_alt, Code::KeyY)),
            ],
        }
    }
    /// `true` is "taken, and pressing it quickens the tray"; `false` is "in use", and the next one is tried.
    fn take<R: Runtime>(&self, app: &AppHandle<R>, door: &Door, combo: Shortcut) -> bool {
        let (handle, door) = (app.clone(), door.clone());
        app.global_shortcut()
            .on_shortcut(combo, move |_, _, event| {
                if event.state() == ShortcutState::Pressed {
                    crate::tray::quicken(&handle, &door);
                }
            })
            .is_ok()
    }
}
