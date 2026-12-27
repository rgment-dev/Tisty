use std::collections::{BTreeMap, HashMap};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tisty_plugin::bridge::holds;
pub use tisty_plugin::capture::PERMISSION;
use tisty_plugin::capture::{Capture, Kept, reason, taking};
use tisty_plugin::locale::SaidCapture;
use tisty_plugin::record::Installed;

use crate::plugin_bridge::Approved;
use crate::plugin_open::Opened;
use crate::to_window::ToWindow;
use crate::{Answer, Refusal, Session, held};

// Past what the window gives a plugin to start and to answer, so the window's own word on it comes first.
// The page waits for its own write however long that takes: given up on sooner, the same words would be sent twice.
const WITHIN: Duration = Duration::from_secs(60);
pub(crate) const FROM: &str = "quick";
const TO: &str = "main";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Modes {
    pub plugin: String,
    pub name: String,
    pub official: bool,
    // Whether it is open now: one that is opening or shut keeps its modes, and what is written waits for it.
    pub open: bool,
    pub captures: Vec<Capture>,
    // By language, the plugin's name and its modes in it.
    pub locales: BTreeMap<String, Words>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Words {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub captures: BTreeMap<String, SaidCapture>,
}

impl Modes {
    fn of(record: &Installed, opened: &Opened) -> Self {
        Self {
            plugin: record.id.clone(),
            name: record.name.clone(),
            official: record.is_official(),
            open: false,
            captures: opened.contributes.captures.clone(),
            locales: opened
                .locales
                .iter()
                .map(|(tongue, said)| {
                    let words = Words {
                        name: said.name.clone(),
                        captures: said.captures.clone(),
                    };
                    (tongue.clone(), words)
                })
                .collect(),
        }
    }
}

/// How the plugin answered, as the window that runs it tells it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase", tag = "how", content = "said")]
pub enum Ended {
    Kept,
    Refused(String),
    Off,
    // No answer came: the words may be written or not.
    Slow,
    Failed,
}

/// The words on their way to the one plugin they were written for.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Handed {
    pub ticket: String,
    pub plugin: String,
    pub mode: String,
    pub text: String,
}

#[derive(Default)]
pub struct Captures {
    // None until the plugins are read for the first time.
    modes: Mutex<Option<Vec<Modes>>>,
    waiting: Mutex<HashMap<String, Sender<Ended>>>,
    // By plugin, the last words handed to it and not seen written yet.
    last: Mutex<HashMap<String, String>>,
}

impl Captures {
    fn now(&self) -> MutexGuard<'_, Option<Vec<Modes>>> {
        self.modes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    // Read with the packages as the window opens them: showing the capture reads no package from the disk.
    pub fn keep<'a>(&self, wanted: impl Iterator<Item = (&'a Installed, &'a Opened)>) {
        *self.now() = Some(Self::sorted(wanted));
    }

    // Asked for before the window opened any: what it reads later is newer, so it stands.
    fn begin(&self, read: impl FnOnce() -> Vec<(Installed, Opened)>) {
        if self.now().is_some() {
            return;
        }
        let read = read();
        let fresh = Self::sorted(read.iter().map(|(record, one)| (record, one)));
        self.now().get_or_insert(fresh);
    }

    fn sorted<'a>(wanted: impl Iterator<Item = (&'a Installed, &'a Opened)>) -> Vec<Modes> {
        let mut fresh: Vec<Modes> = wanted
            .filter(|(_, opened)| !opened.contributes.captures.is_empty())
            .map(|(record, opened)| Modes::of(record, opened))
            .collect();
        // Tisty's own first; the rest by id, so a mode does not move as others come and go.
        fresh.sort_by(|one, other| {
            (!one.official, &one.plugin).cmp(&(!other.official, &other.plugin))
        });
        fresh
    }

    // Judged at every look: what was turned off or taken back since the packages were read offers nothing.
    pub fn offered(
        &self,
        approved: &Approved,
        wanted: impl Fn(&str) -> Option<Installed>,
    ) -> Vec<Modes> {
        let known = self.now().clone().unwrap_or_default();
        known
            .into_iter()
            .filter_map(|one| {
                let running = approved.record(&one.plugin);
                let open = running.is_some();
                running
                    .or_else(|| wanted(&one.plugin))
                    .filter(|record| holds(record, PERMISSION))
                    .map(|_| Modes { open, ..one })
            })
            .collect()
    }

    /// Each `plugin/mode` that may have a shortcut of its own.
    pub fn with_shortcut(&self) -> Vec<String> {
        let now = self.now();
        let each = now.iter().flatten().flat_map(|one| {
            let its = one.captures.iter().filter(|mode| mode.shortcut);
            its.map(|mode| format!("{}/{}", one.plugin, mode.id))
        });
        each.collect()
    }

    fn admitted(&self, approved: &Approved, plugin: &str, mode: &str, text: &str) -> Answer<()> {
        let record = approved
            .record(plugin)
            .ok_or_else(|| Refusal::of("captureOff"))?;
        let modes = self.now();
        let captures = modes
            .iter()
            .flatten()
            .find(|one| one.plugin == plugin)
            .map_or(&[][..], |one| &one.captures);
        taking(&record, captures, mode, text)
            .map(|_| ())
            .map_err(|why| match why {
                Kept::Denied | Kept::NoMode => Refusal::of("captureOff"),
                Kept::Empty => Refusal::of("untitled"),
                Kept::TooLong => Refusal::of("captureTooLong"),
            })
    }

    fn began(&self) -> (String, Receiver<Ended>) {
        let ticket = ulid::Ulid::generate().to_string();
        let (told, ended) = channel();
        self.waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(ticket.clone(), told);
        (ticket, ended)
    }

    fn done(&self, ticket: &str) -> Option<Sender<Ended>> {
        self.waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(ticket)
    }

    /// Hands the words over and waits for them to be kept: whatever else happens, whoever wrote them still has them.
    pub fn deliver(
        &self,
        approved: &Approved,
        plugin: &str,
        mode: &str,
        text: &str,
        within: Duration,
        hand: impl FnOnce(Handed) -> bool,
    ) -> Answer<()> {
        self.admitted(approved, plugin, mode, text)?;
        let (ticket, ended) = self.began();
        self.last
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(plugin.to_owned(), text.to_owned());
        let sent = hand(Handed {
            ticket: ticket.clone(),
            plugin: plugin.to_owned(),
            mode: mode.to_owned(),
            text: text.to_owned(),
        });
        let said = match sent {
            true => ended.recv_timeout(within),
            false => Ok(Ended::Off),
        };
        self.done(&ticket);
        match said {
            Ok(Ended::Kept) => Ok(()),
            Ok(Ended::Refused(why)) => Err(match reason(&why) {
                Some(why) => Refusal::about("captureSaid", why.to_owned()),
                None => Refusal::of("captureFailed"),
            }),
            Ok(Ended::Off) => Err(Refusal::of("captureOff")),
            Ok(Ended::Failed) | Err(RecvTimeoutError::Disconnected) => {
                Err(Refusal::of("captureFailed"))
            }
            Ok(Ended::Slow) | Err(RecvTimeoutError::Timeout) => Err(Refusal::of("captureSlow")),
        }
    }

    /// What the person last captured for this plugin, until it is written.
    pub fn last(&self, plugin: &str) -> Option<String> {
        let last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        last.get(plugin).cloned()
    }

    /// Those words count once: with them written, the same ones again are the plugin's.
    pub fn written(&self, plugin: &str, args: &serde_json::Value) {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        let said = args.get("text").and_then(serde_json::Value::as_str);
        if last.get(plugin).map(|one| one.trim()) == said.map(str::trim) {
            last.remove(plugin);
        }
    }

    pub fn answered(&self, ticket: &str, said: Ended) {
        if let Some(waiting) = self.done(ticket) {
            let _ = waiting.send(said);
        }
    }
}

pub(crate) fn only(window: &tauri::WebviewWindow, label: &str) -> Answer<()> {
    match window.label() == label {
        true => Ok(()),
        false => Err(Refusal::of("notAllowed")),
    }
}

/// Whether the shortcut of a mode has something to open. Before the plugins are read the window finds out by itself.
pub fn may_take<R: tauri::Runtime>(app: &tauri::AppHandle<R>, mode: &str) -> bool {
    use tauri::Manager;
    app.try_state::<Captures>().is_some_and(|captures| {
        captures.now().is_none() || captures.with_shortcut().iter().any(|one| one == mode)
    })
}

/// The modes that the plugins the person wants on add to the quick capture.
#[tauri::command(async)]
pub fn plugin_captures(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
    captures: tauri::State<'_, Captures>,
    approved: tauri::State<'_, Approved>,
) -> Vec<Modes> {
    use tauri::Manager;
    let (cache, community) = {
        let now = held(&session);
        (
            now.paths.plugins(),
            crate::answers::plugins::community_on(&now),
        )
    };
    if app.try_state::<crate::plugin_frame::Live>().is_some() {
        captures.begin(|| {
            let backs = crate::plugin_bundled::backs_at(&cache);
            crate::plugin_open::capturing(&cache, community, &backs, &[])
        });
    }
    captures.offered(&approved, |id| {
        crate::plugin_open::wanted(&cache, community, id)
    })
}

/// The person kept these words in a plugin's mode; it answers once the plugin says it wrote them.
#[tauri::command]
pub async fn plugin_capture(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    plugin: String,
    mode: String,
    text: String,
) -> Answer<()> {
    use tauri::Manager;
    only(&window, FROM)?;
    crate::elsewhere(move || {
        let captures = app.state::<Captures>();
        let approved = app.state::<Approved>();
        captures.deliver(&approved, &plugin, &mode, &text, WITHIN, |handed| {
            app.get_webview_window(TO).is_some()
                && ToWindow::PluginCapture(handed).to(&app, TO).is_ok()
        })
    })
    .await?
}

#[tauri::command]
pub fn plugin_captured(
    window: tauri::WebviewWindow,
    captures: tauri::State<'_, Captures>,
    ticket: String,
    ended: Ended,
) -> Answer<()> {
    only(&window, TO)?;
    captures.answered(&ticket, ended);
    Ok(())
}

#[cfg(test)]
#[path = "plugin_capture_test.rs"]
mod tests;
