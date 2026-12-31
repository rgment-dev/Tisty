use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, MutexGuard, PoisonError};

use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};
use tisty_core::witness::{self, channel};

use crate::platform::{Current, GlobalShortcut};
use crate::plugins::running::capture::Captures;
use crate::{Answer, Refusal, Session, held};

pub(crate) const OFF: &str = "off";
const TASK: &str = "task";
const MODE: &str = "plugin:";

/// What a shortcut opens the quick window for. Said wrong it is refused, since a mode never turns into a task.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(try_from = "String")]
pub enum Door {
    Task,
    /// A mode of a plugin, as `plugin/mode`.
    Mode(String),
}

impl TryFrom<String> for Door {
    type Error = &'static str;

    fn try_from(said: String) -> Result<Self, Self::Error> {
        if said == TASK {
            return Ok(Self::Task);
        }
        said.strip_prefix(MODE)
            .filter(|mode| {
                mode.split_once('/')
                    .is_some_and(|(plugin, id)| !plugin.is_empty() && !id.is_empty())
            })
            .map(|mode| Self::Mode(mode.to_owned()))
            .ok_or("neither a task nor a mode of a plugin")
    }
}

impl Door {
    pub(crate) fn named(&self) -> String {
        match self {
            Self::Task => TASK.to_owned(),
            Self::Mode(mode) => format!("{MODE}{mode}"),
        }
    }

    fn combo(&self, said: &str) -> Option<Shortcut> {
        Current
            .offered(self)
            .into_iter()
            .find(|(named, _)| *named == said)
            .map(|(_, combo)| combo)
    }
}

type Keys = HashMap<Door, String>;

#[derive(Default)]
pub(crate) struct Bound(Mutex<Keys>);

impl Bound {
    pub(crate) fn held(&self, door: &Door) -> Option<String> {
        self.now().get(door).cloned()
    }

    fn now(&self) -> MutexGuard<'_, Keys> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The first keys as Tisty starts: those of a task, and those picked for the modes of the plugins left on.
pub(crate) fn begin<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    task: Option<&str>,
    modes: Vec<(String, String)>,
) -> Bound {
    let mut now = Keys::new();
    now.extend(listen_for_a_task(app, task).map(|keys| (Door::Task, keys)));
    for (mode, keys) in modes {
        take_for(app, &mut now, mode, keys);
    }
    Bound(Mutex::new(now))
}

fn listen_for_a_task<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    chosen: Option<&str>,
) -> Option<String> {
    if chosen == Some(OFF) {
        return None;
    }
    if let Some(said) = chosen
        && let Some(wanted) = Door::Task.combo(said)
    {
        if Current.take(app, &Door::Task, wanted) {
            return Some(said.to_string());
        }
        witness::note(
            channel::WINDOW,
            "the chosen shortcut was taken, so another stands in",
            &[],
        );
    }
    for (said, combo) in Current.offered(&Door::Task) {
        if chosen != Some(said) && Current.take(app, &Door::Task, combo) {
            return Some(said.to_string());
        }
    }
    witness::warn(channel::WINDOW, "no shortcut was free", &[]);
    None
}

// Ctrl+Alt is AltGr on many layouts, so a mode takes the keys the person picked for it and no other.
fn take_for<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    now: &mut Keys,
    mode: String,
    keys: String,
) {
    let door = Door::Mode(mode);
    let Some(combo) = door.combo(&keys) else {
        return;
    };
    if Current.take(app, &door, combo) {
        now.insert(door, keys);
    } else {
        witness::note(
            channel::WINDOW,
            "the shortcut chosen for a mode was taken, so it has none",
            &[],
        );
    }
}

// What is let go, and what is taken, for only these modes to have the keys picked for them.
fn owed(
    now: &Keys,
    modes: &[String],
    picked: &BTreeMap<String, String>,
) -> (Vec<Door>, Vec<(String, String)>) {
    let gone = now
        .keys()
        .filter(|door| matches!(door, Door::Mode(mode) if !modes.contains(mode)))
        .cloned()
        .collect();
    let fresh = modes
        .iter()
        .filter(|mode| !now.contains_key(&Door::Mode((*mode).clone())))
        .filter_map(|mode| Some((mode.clone(), picked.get(mode)?.clone())))
        .filter(|(_, keys)| keys != OFF)
        .collect();
    (gone, fresh)
}

/// The keys of the modes follow the plugins: one turned off lets go of its own, and has them back once it is on.
/// Never on the window's thread: a key is taken and let go there, so whoever holds these waits for it.
pub(crate) fn follow<R: tauri::Runtime>(app: &tauri::AppHandle<R>, captures: &Captures) {
    use tauri::Manager;
    let Some(bound) = app.try_state::<Bound>() else {
        return;
    };
    // Kept while the keys change, in the order `keep_shortcut` takes both: keys just turned off never come back.
    let kept = app.state::<Mutex<Session>>();
    let session = held(&kept);
    let picked = session.config.mode_keys();
    let mut now = bound.now();
    // Read under both: of two that follow at once, the last one has the newest.
    let (gone, fresh) = owed(&now, &captures.with_shortcut(), &picked);
    for door in gone {
        if let Some(combo) = now.remove(&door).and_then(|keys| door.combo(&keys)) {
            let _ = app.global_shortcut().unregister(combo);
        }
    }
    for (mode, keys) in fresh {
        take_for(app, &mut now, mode, keys);
    }
}

fn free(door: &Door, now: &Keys) -> Vec<&'static str> {
    Current
        .offered(door)
        .into_iter()
        .map(|(said, _)| said)
        .filter(|said| {
            !now.iter()
                .any(|(other, keys)| other != door && keys == said)
        })
        .collect()
}

#[tauri::command(async)]
pub fn shortcuts_offered(bound: tauri::State<'_, Bound>, door: Door) -> Vec<&'static str> {
    free(&door, &bound.now())
}

#[tauri::command(async)]
pub fn shortcut(bound: tauri::State<'_, Bound>, door: Door) -> Option<String> {
    bound.held(&door)
}

#[tauri::command]
pub fn keep_shortcut(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
    bound: tauri::State<'_, Bound>,
    keys: String,
    door: Door,
) -> Answer<Option<String>> {
    let wanted = match keys.as_str() {
        OFF => None,
        said => Some(door.combo(said).ok_or_else(|| Refusal::of("keysUnknown"))?),
    };
    // The session first and then the shortcut, the order every other reader takes them in.
    let mut session = held(&session);
    let mut now = bound.now();
    let was = now.get(&door).and_then(|said| door.combo(said));
    let back = |now: &mut Keys| {
        if was.is_none_or(|was| !Current.take(&app, &door, was)) {
            now.remove(&door);
        }
    };
    if let Some(was) = was {
        let _ = app.global_shortcut().unregister(was);
    }
    if let Some(wanted) = wanted
        && !Current.take(&app, &door, wanted)
    {
        back(&mut now);
        return Err(Refusal::about("keysTaken", keys));
    }
    let kept = session.keep(|config| match &door {
        Door::Task => config.quick_keys = Some(keys.clone()),
        Door::Mode(mode) => config.keep_mode_keys(mode, &keys, OFF),
    });
    if let Err(refused) = kept {
        if let Some(wanted) = wanted {
            let _ = app.global_shortcut().unregister(wanted);
        }
        back(&mut now);
        return Err(refused);
    }
    match wanted {
        Some(_) => now.insert(door.clone(), keys),
        None => now.remove(&door),
    };
    Ok(now.get(&door).cloned())
}

#[cfg(test)]
#[path = "quick_keys_test.rs"]
mod tests;
