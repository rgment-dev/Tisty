//! Where the person records sound or takes a photo for whoever asked: nothing leaves that window's memory until they accept it.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tauri::webview::{PermissionKind, PermissionResponse};
use tauri::{AppHandle, Manager};
use tisty_core::witness::{self, Fact, channel as told_in};

use crate::platform::{Current, Devices, Sight};
use crate::{Answer, Refusal};

pub const RECORDER: &str = "recorder-";
/// An hour of sound at 100,000 bits a second, the least Windows makes, takes 45 MB.
pub const LARGEST: usize = 64 * 1024 * 1024;

const LOOKS_EVERY: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Sound,
    Photo,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Asked {
    /// Who asks, as the person knows it.
    pub who: String,
    pub kind: Kind,
    /// The most seconds of sound.
    pub seconds: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Mp4,
    Webm,
    Jpeg,
}

impl Form {
    pub fn ending(self) -> &'static str {
        match self {
            Self::Mp4 => "m4a",
            Self::Webm => "webm",
            Self::Jpeg => "jpg",
        }
    }

    // By its own bytes, never by what the page says of them.
    fn of(kind: Kind, bytes: &[u8]) -> Option<Self> {
        match kind {
            Kind::Photo => bytes.starts_with(&[0xff, 0xd8, 0xff]).then_some(Self::Jpeg),
            Kind::Sound if bytes.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) => Some(Self::Webm),
            Kind::Sound => (bytes.get(4..8) == Some(b"ftyp")).then_some(Self::Mp4),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taken {
    pub bytes: Vec<u8>,
    pub form: Form,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// Where it is kept.
    Kept(String),
    /// The person closed it or put it aside, or whoever asked is gone.
    Declined,
    /// The system does not let Tisty use the microphone or the camera.
    Barred,
    /// This computer has none.
    Absent,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Said {
    Declined,
    Barred,
    Absent,
    Failed,
}

impl From<Said> for Ended {
    fn from(said: Said) -> Self {
        match said {
            Said::Declined => Self::Declined,
            Said::Barred => Self::Barred,
            Said::Absent => Self::Absent,
            Said::Failed => Self::Failed,
        }
    }
}

/// Keeps what the person accepts and says where. While it cannot, the window stays open with it.
pub type Keeps = Arc<dyn Fn(&Taken) -> Answer<String> + Send + Sync>;

struct Going {
    label: String,
    asked: Asked,
    keeps: Keeps,
    ended: Sender<Ended>,
    /// Whether there is something in it to lose, as its page says.
    holds: bool,
    /// Whether leaving Tisty already stopped at it once.
    stayed: bool,
}

/// One at a time: there is one microphone, and one person to ask.
#[derive(Default)]
pub struct Recorder {
    going: Mutex<Option<Going>>,
    made: AtomicU64,
}

impl Recorder {
    fn held(&self) -> MutexGuard<'_, Option<Going>> {
        self.going.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn starts(&self, asked: Asked, keeps: Keeps) -> Option<(String, Receiver<Ended>)> {
        let mut going = self.held();
        if going.is_some() {
            return None;
        }
        let label = format!("{RECORDER}{}", self.made.fetch_add(1, Ordering::Relaxed));
        let (ended, waits) = channel();
        *going = Some(Going {
            label: label.clone(),
            asked,
            keeps,
            ended,
            holds: false,
            stayed: false,
        });
        Some((label, waits))
    }

    fn asked(&self, label: &str) -> Option<Asked> {
        let going = self.held();
        let mine = going.as_ref().filter(|one| one.label == label)?;
        Some(mine.asked.clone())
    }

    fn keeps(&self, label: &str) -> Option<(Asked, Keeps)> {
        let going = self.held();
        let mine = going.as_ref().filter(|one| one.label == label)?;
        Some((mine.asked.clone(), Arc::clone(&mine.keeps)))
    }

    fn holds(&self, label: &str, something: bool) {
        let mut going = self.held();
        if let Some(mine) = going.as_mut().filter(|one| one.label == label) {
            mine.holds = something;
        }
    }

    /// Once for each that has something to lose: leaving again goes on.
    fn stays(&self) -> Option<String> {
        let mut going = self.held();
        let mine = going.as_mut().filter(|one| one.holds && !one.stayed)?;
        mine.stayed = true;
        Some(mine.label.clone())
    }

    /// Only the first word counts: closing the window after it was accepted takes nothing back.
    fn ends(&self, label: &str, how: Ended) -> bool {
        let mut going = self.held();
        let Some(mine) = going.take_if(|one| one.label == label) else {
            return false;
        };
        let _ = mine.ended.send(how);
        true
    }

    fn lets(&self, label: &str, what: &PermissionKind) -> PermissionResponse {
        let wanted = match what {
            PermissionKind::Microphone => Kind::Sound,
            PermissionKind::Camera => Kind::Photo,
            _ => return PermissionResponse::Default,
        };
        match self.asked(label).is_some_and(|asked| asked.kind == wanted) {
            true => PermissionResponse::Allow,
            false => PermissionResponse::Deny,
        }
    }
}

/// The microphone and the camera are only for the window that records, and only the one it was opened for.
pub fn lets(webview: &tauri::Webview, what: &PermissionKind) -> PermissionResponse {
    webview.state::<Recorder>().lets(webview.label(), what)
}

/// Whether Tisty stays open for a window that records, which then asks the person what to do with what it has.
pub fn stays<R: tauri::Runtime>(app: &AppHandle<R>) -> bool {
    let label = app.try_state::<Recorder>().and_then(|all| all.stays());
    let Some(window) = label.and_then(|label| app.get_webview_window(&label)) else {
        return false;
    };
    crate::viewing::brought(&window);
    window.close().is_ok()
}

/// The window while it is open. Dropped, it closes, and what it had not handed over is gone.
pub struct Recording<R: tauri::Runtime = tauri::Wry> {
    app: AppHandle<R>,
    label: String,
    waits: Receiver<Ended>,
}

impl<R: tauri::Runtime> Recording<R> {
    /// Waits for the person, for as long as whoever asked is there.
    pub fn ended(self, gone: impl Fn() -> bool) -> Ended {
        loop {
            match self.waits.recv_timeout(LOOKS_EVERY) {
                Ok(how) => return how,
                Err(RecvTimeoutError::Disconnected) => return Ended::Failed,
                Err(RecvTimeoutError::Timeout) if gone() => return Ended::Declined,
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

impl<R: tauri::Runtime> Drop for Recording<R> {
    fn drop(&mut self) {
        self.app
            .state::<Recorder>()
            .ends(&self.label, Ended::Declined);
        if let Some(window) = self.app.get_webview_window(&self.label) {
            let _ = window.destroy();
        }
    }
}

/// Nothing if one is open already.
pub fn begin(app: &AppHandle, asked: Asked, keeps: Keeps) -> Option<Recording> {
    let lang = crate::viewing::lang_of(app);
    let (title, size) = match asked.kind {
        Kind::Sound => ("recordSound", (440.0, 270.0)),
        Kind::Photo => ("recordPhoto", (560.0, 480.0)),
    };
    let (label, waits) = app.state::<Recorder>().starts(asked, keeps)?;
    let page = tauri::WebviewUrl::App(crate::refusing::page(lang).into());
    let made = crate::engine::window(app, &label, page)
        .title(crate::native::text(lang, title))
        .inner_size(size.0, size.1)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        // Whoever records has to see that it goes on, whatever other window they are in.
        .always_on_top(true)
        .visible(false)
        .center()
        .build();
    let recording = Recording {
        app: app.clone(),
        label,
        waits,
    };
    match made {
        Ok(window) => {
            Current.asks_each_time(&window);
            crate::viewing::shown_late(&window, false);
            Current.docked(app, true);
            let (gone, label) = (app.clone(), recording.label.clone());
            window.on_window_event(move |event| {
                if matches!(event, tauri::WindowEvent::Destroyed) {
                    gone.state::<Recorder>().ends(&label, Ended::Declined);
                    Current.undock_unless_seen(&gone, &label);
                }
            });
        }
        Err(why) => {
            witness::warn(
                told_in::WINDOW,
                "the window that records would not open",
                &[("why", Fact::Why(why.to_string()))],
            );
            app.state::<Recorder>()
                .ends(&recording.label, Ended::Failed);
        }
    }
    Some(recording)
}

#[tauri::command]
pub fn recording_asked(
    window: tauri::WebviewWindow,
    recorder: tauri::State<'_, Recorder>,
) -> Answer<Asked> {
    recorder
        .asked(window.label())
        .ok_or_else(|| Refusal::of("notAllowed"))
}

/// Said as it begins to record and as there is nothing left of it.
#[tauri::command(async)]
pub fn recording_holds(
    something: bool,
    window: tauri::WebviewWindow,
    recorder: tauri::State<'_, Recorder>,
) {
    recorder.holds(window.label(), something);
}

#[tauri::command(async)]
pub fn recording_ended(
    how: Said,
    window: tauri::WebviewWindow,
    recorder: tauri::State<'_, Recorder>,
) {
    if recorder.ends(window.label(), how.into()) {
        let _ = window.destroy();
    }
}

#[tauri::command(async)]
pub fn recording_taken(
    request: tauri::ipc::Request<'_>,
    window: tauri::WebviewWindow,
    recorder: tauri::State<'_, Recorder>,
) -> Answer<()> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(Refusal::of("cannotRead"));
    };
    accepted(&recorder, window.label(), bytes)?;
    let _ = window.destroy();
    Ok(())
}

fn accepted(recorder: &Recorder, label: &str, bytes: &[u8]) -> Answer<()> {
    let (asked, keeps) = recorder
        .keeps(label)
        .ok_or_else(|| Refusal::of("notAllowed"))?;
    if bytes.len() > LARGEST {
        return Err(Refusal::about(
            "attachmentTooBig",
            crate::weighed(LARGEST as u64),
        ));
    }
    let form = Form::of(asked.kind, bytes).ok_or_else(|| Refusal::of("cannotRead"))?;
    let bytes = bytes.to_vec();
    let at = keeps(&Taken { bytes, form })?;
    recorder.ends(label, Ended::Kept(at));
    Ok(())
}

#[cfg(test)]
#[path = "recording_test.rs"]
mod tests;
