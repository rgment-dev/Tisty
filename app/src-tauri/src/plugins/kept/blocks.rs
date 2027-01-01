use std::sync::Mutex;

use tauri::AppHandle;
use tisty_core::api::documents::docs;
use tisty_core::api::documents::history::Writer;
use tisty_core::api::mcp::agent::through_plugin;
use tisty_core::event::Whence;
use tisty_markdown::diagrams::{self, Place, Seek, Unwritten};
use tisty_plugin::record::Installed;

use crate::answers::papers::unwritten;
use crate::to_window::{ToWindow, wrote_in};
use crate::viewing::known_block::{is_doubtful, known_again};
use crate::viewing::{self, Fenced, Shown, Views};
use crate::{Answer, Refusal, Session, unfinished};

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockWritten {
    pub via: String,
    pub title: String,
}

impl BlockWritten {
    /// What the person is told of a write in that block, by who wrote it.
    pub(crate) fn told(who: &Installed, fenced: &Fenced) -> Option<Self> {
        (!who.is_official()).then(|| Self {
            via: through_plugin(&fenced.plugin),
            title: fenced.paper.title.clone(),
        })
    }
}

/// The words of a plugin on their way to the block of a document.
pub(crate) struct Writing<'a> {
    pub fenced: Fenced,
    pub now: &'a str,
    /// What the block says, as whoever writes knows it.
    pub was: String,
    /// Whether they may be what an agent told the plugin.
    pub talks: bool,
    /// What the person is told once they are in.
    pub told: Option<BlockWritten>,
    /// Asked with the document in hand, right before it is written.
    pub may: &'a dyn Fn(&Session) -> Answer<()>,
    /// Hears how the whole document will read, right before it is written.
    pub about: &'a dyn Fn(&str) -> Answer<()>,
}

/// What became of the words of a block on their way to its document.
pub(crate) struct Put {
    /// The block as its window knows it from here on.
    kept: Fenced,
    /// What it says instead, when somebody else changed it: nothing was written.
    pub says: Option<String>,
    stirred: Option<viewing::Stirred>,
    told: Option<BlockWritten>,
}

impl Put {
    pub(crate) fn shown(self, app: &AppHandle, label: Option<&str>, views: &Views) {
        if let Some(label) = label {
            viewing::reshow(views, label, Shown::Block(self.kept));
        }
        if let Some(stirred) = self.stirred {
            wrote_in(app, stirred);
        }
        if let Some(told) = self.told {
            let _ = ToWindow::BlockWritten(told).to(app, "main");
        }
    }
}

pub(crate) fn put(session: &Mutex<Session>, writing: Writing<'_>) -> Answer<Put> {
    let Writing {
        fenced,
        now,
        was,
        talks,
        told,
        may,
        about,
    } = writing;
    let file = fenced.paper.file.clone();
    let knew = fenced.knew.clone();
    let via = through_plugin(&fenced.plugin);
    let seek = Seek::Fence(&fenced.language);
    {
        let (mut session, alone) = crate::answers::papers::held_alone(session)?;
        if unfinished::left() {
            return Err(Refusal::of("notAllowed"));
        }
        may(&session)?;
        let mut written = Err(Unwritten::Moved);
        let mut before = String::new();
        let mut heard = Ok(());
        let by = Writer::now(session.paths.data(), Some(via.clone()));
        let body = docs::amend(&alone, &by, &file, |text| {
            before = text.to_string();
            if is_doubtful(&knew, fenced.place, text, seek, &was) {
                return None;
            }
            written = rewritten(text, seek, fenced.place, &was, now);
            let body = written.as_ref().ok().map(|(body, _)| body.clone())?;
            heard = about(&body);
            (heard.is_ok() && body != text).then_some(body)
        })
        .map_err(unwritten)?;
        drop(alone);
        heard?;
        let place = match written {
            Ok((_, place)) => place,
            Err(Unwritten::Unread) => {
                return Err(Refusal::about("pieceUnread", fenced.paper.title));
            }
            Err(Unwritten::Moved) => {
                let Some((place, says)) = known_again(&knew, fenced.place, &before, seek, &was)
                else {
                    return Err(Refusal::about("blockGone", fenced.paper.title));
                };
                let kept = Fenced {
                    place,
                    knew: before.into(),
                    ..fenced
                };
                return Ok(Put {
                    kept,
                    says: Some(says),
                    stirred: None,
                    told: None,
                });
            }
        };
        let kept = Fenced {
            place,
            was: diagrams::as_read(now),
            knew: body.as_deref().unwrap_or(&before).into(),
            ..fenced
        };
        let Some(body) = body else {
            return Ok(Put {
                kept,
                says: None,
                stirred: None,
                told: None,
            });
        };
        session.corpus.forget(&file);
        let from = Whence::default().talking(talks);
        session.words_from(from, |now| now.retell_by_plugin(&file, &body, via));
        Ok(Put {
            kept,
            says: None,
            stirred: Some(viewing::Stirred::of(&file, &before, &body)),
            told,
        })
    }
}

pub(crate) fn rewritten(
    text: &str,
    seek: Seek,
    place: Place,
    was: &str,
    now: &str,
) -> Result<(String, Place), Unwritten> {
    match diagrams::redrawn_sought(text, seek, place, was, now) {
        Err(Unwritten::Moved) => {
            diagrams::redrawn_sought(text, seek, place, &diagrams::as_read(was), now)
        }
        done => done,
    }
}

/// The block this window has open, and whose it is.
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn fenced_of(views: &Views, label: &str) -> Option<Fenced> {
    match viewing::shown_in(views, label).ok()? {
        Shown::Block(fenced) => Some(fenced),
        _ => None,
    }
}
