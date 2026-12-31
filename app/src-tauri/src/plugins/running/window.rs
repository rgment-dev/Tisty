use std::sync::Mutex;

use tauri::{AppHandle, Manager};
use tisty_core::State;
use tisty_core::api::documents::docs;
use tisty_core::api::documents::history::Writer;
use tisty_core::api::mcp::agent::through_plugin;
use tisty_core::api::syncing::agents;
use tisty_core::event::Whence;
use tisty_markdown::diagrams::{self, Place, Seek, Unwritten};
use tisty_plugin::backing::Backs;
use tisty_plugin::bridge::holds;
use tisty_plugin::fences;
use tisty_plugin::record::Installed;

use crate::answers::papers::{unwritten, writable};
use crate::plugin_lending::{Drawn, opens_window};
use crate::plugins::kept::approved::Approved;
use crate::plugins::running::bundled::backs_at;
use crate::plugins::running::open::{Opened, listed, record_now};
use crate::plugins::running::unsaved;
use crate::to_window::{ToWindow, wrote_in};
use crate::viewing::brought;
use crate::viewing::known_block::{is_doubtful, known_again};
use crate::viewing::{self, Fenced, Paper, Shown, Views};
use crate::{Answer, Refusal, Session, UNFINISHED, held, unfinished};

pub const WRITE: &str = "blocks.write";
const BLOCKS: &str = "ui.blocks";

// Sent by Tisty's own page in the window, never by the plugin's frame.
#[derive(Debug, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BlockAsked {
    Open {
        paper: Paper,
        at: usize,
        nth: usize,
        source: String,
        plugin: String,
        language: String,
    },
    Write {
        now: String,
        over: Option<String>,
    },
    Accept {
        now: String,
        over: Option<String>,
    },
    Unsaved {
        unsaved: bool,
    },
    Heard {
        round: u64,
    },
    Answers,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockShown {
    pub paper: Paper,
    pub source: String,
    pub language: String,
    pub window: String,
    pub plugin: Opened,
    pub asks: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockWritten {
    pub via: String,
    pub title: String,
}

pub(super) fn open_one(session: &Mutex<Session>, id: &str) -> Answer<Opened> {
    let home = held(session).paths.plugins();
    open_by(session, id, &backs_at(&home))
}

fn open_by(session: &Mutex<Session>, id: &str, backs: Backs<'_>) -> Answer<Opened> {
    let (home, drawer) = {
        let now = held(session);
        (now.paths.plugins(), now.config.plugins_mermaid.clone())
    };
    let mut open = listed(&home, backs)
        .into_iter()
        .map(|(_, one)| one)
        .find(|one| one.id == id)
        .ok_or_else(|| Refusal::of("notAllowed"))?;
    if drawer.as_deref() != Some(id) {
        fences::withheld(&mut open.contributes);
    }
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::kept::drawers::Chosen::read(&held(session).paths.private())
        .kept_to(id, &mut open.contributes);
    Ok(open)
}

// Read from disk at each write, so a grant taken back or a plugin removed stops a window already open;
// what the bridge closed stays closed, even where its stop could not be written.
fn granted_now(
    session: &Mutex<Session>,
    approved: &Approved,
    fenced: &Fenced,
) -> Option<Installed> {
    let judged = approved.record(&fenced.plugin)?;
    let home = held(session).paths.plugins();
    record_now(&home, &fenced.plugin).filter(|now| now.is_as_judged(&judged))
}

fn granted(session: &Mutex<Session>, approved: &Approved, fenced: &Fenced) -> Answer<Installed> {
    granted_now(session, approved, fenced).ok_or_else(|| Refusal::of("notAllowed"))
}

pub(crate) fn may_write(record: Option<Installed>, alone: bool) -> Answer<Installed> {
    record
        .filter(|one| holds(one, BLOCKS) && (!alone || holds(one, WRITE)))
        .ok_or_else(|| Refusal::of("blockDenied"))
}

struct Hand {
    accepted: bool,
    official: bool,
}

impl Hand {
    fn of(record: Option<&Installed>, accepted: bool) -> Self {
        Self {
            accepted,
            official: record.is_some_and(Installed::is_official),
        }
    }

    fn told(&self, via: &str, title: &str) -> Option<BlockWritten> {
        (!self.official).then(|| BlockWritten {
            via: via.to_owned(),
            title: title.to_owned(),
        })
    }
}

pub(crate) fn asks_first(
    root: &std::path::Path,
    state: &State,
    file: &str,
    plugin: &Installed,
    drawn: Drawn,
) -> Answer<bool> {
    writable(state, file)?;
    let kept = state
        .docs
        .values()
        .find(|one| one.file == file)
        .ok_or_else(|| Refusal::of("noSuchDoc"))?;
    if !opens_window(state, plugin, kept, drawn) {
        return Err(Refusal::of("blockKept"));
    }
    Ok(agents::owns(root, state, kept))
}

pub(crate) fn may_change(
    root: &std::path::Path,
    state: &State,
    file: &str,
    plugin: &Installed,
    drawn: Drawn,
    accepted: bool,
) -> Answer<()> {
    match asks_first(root, state, file, plugin, drawn)? && !accepted {
        true => Err(Refusal::of("blockKept")),
        false => Ok(()),
    }
}

pub(crate) fn window_of(plugin: &Opened, language: &str) -> Answer<String> {
    if !plugin.granted.iter().any(|one| one == BLOCKS) {
        return Err(Refusal::of("notAllowed"));
    }
    plugin
        .contributes
        .blocks
        .iter()
        .find(|one| one.language == language)
        .and_then(|one| one.window.clone())
        .ok_or_else(|| Refusal::of("notAllowed"))
}

pub fn showing(app: &AppHandle, fenced: Fenced) -> Answer<BlockShown> {
    let session = app.state::<Mutex<Session>>();
    let plugin = open_one(&session, &fenced.plugin)?;
    let window = window_of(&plugin, &fenced.language)?;
    let record = granted(&session, &app.state::<Approved>(), &fenced)?;
    let asks = {
        let session = held(&session);
        asks_first(
            &session.paths.docs(),
            &session.state,
            &fenced.paper.file,
            &record,
            (session.config.plugins_mermaid.as_deref(), &fenced.language),
        )?
    };
    Ok(BlockShown {
        paper: fenced.paper,
        source: fenced.was,
        language: fenced.language,
        window,
        plugin,
        asks,
    })
}

fn fenced_in(views: &Views, window: &tauri::WebviewWindow) -> Answer<Fenced> {
    match viewing::shown_in(views, window.label())? {
        Shown::Block(fenced) => Ok(fenced),
        _ => Err(Refusal::of("notAllowed")),
    }
}

#[tauri::command(async)]
pub fn plugin_block(
    app: AppHandle,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    views: tauri::State<'_, Views>,
    approved: tauri::State<'_, Approved>,
    asked: BlockAsked,
) -> Answer<Option<String>> {
    match asked {
        BlockAsked::Open {
            paper,
            at,
            nth,
            source,
            plugin,
            language,
        } => {
            if window.label() != "main" {
                return Err(Refusal::of("notAllowed"));
            }
            window_of(&open_one(&session, &plugin)?, &language)?;
            let fenced = Fenced {
                paper,
                place: Place { at, nth },
                was: source,
                knew: "".into(),
                language,
                plugin,
            };
            let record = granted(&session, &approved, &fenced)?;
            open(&app, &session, &views, &record, fenced).map(|()| None)
        }
        BlockAsked::Write { now, over } => UNFINISHED.of_window(window.label(), || {
            let _asked = UNFINISHED.after();
            let fenced = fenced_in(&views, &window)?;
            let record = may_write(granted_now(&session, &approved, &fenced), true)?;
            let hand = Hand::of(Some(&record), false);
            write(
                &app, &window, &session, &views, &record, fenced, &now, over, &hand,
            )
        }),
        BlockAsked::Accept { now, over } => UNFINISHED.of_window(window.label(), || {
            let _asked = UNFINISHED.after();
            let fenced = fenced_in(&views, &window)?;
            let record = may_write(granted_now(&session, &approved, &fenced), false)?;
            let hand = Hand::of(Some(&record), true);
            let open = fenced.clone();
            let written = || {
                write(
                    &app, &window, &session, &views, &record, open, &now, over, &hand,
                )
            };
            #[cfg(tisty_flag = "plugin_api_next")]
            let written =
                || crate::plugin_next::drafts::accepting(&app, &record, fenced, &now, written);
            written()
        }),
        BlockAsked::Unsaved { unsaved } => {
            fenced_in(&views, &window)?;
            viewing::mark_unsaved(&views, window.label(), unsaved);
            Ok(None)
        }
        BlockAsked::Answers => {
            fenced_in(&views, &window)?;
            unsaved::answers(&views, window.label());
            Ok(None)
        }
        BlockAsked::Heard { round } => {
            fenced_in(&views, &window)?;
            unsaved::heard(&app, window.label(), round, true);
            Ok(None)
        }
    }
}

#[tauri::command(async)]
pub fn plugin_block_order(
    app: AppHandle,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    views: tauri::State<'_, Views>,
) -> Answer<usize> {
    let fenced = fenced_in(&views, &window)?;
    let plugin = open_one(&session, &fenced.plugin)?;
    let body = viewing::doc_body(&app, &fenced.paper.file)?;
    Ok(order_in(&body, &plugin, &fenced))
}

fn order_in(body: &str, plugin: &Opened, fenced: &Fenced) -> usize {
    let seek = Seek::Fence(&fenced.language);
    let place = diagrams::still_sought(body, seek, fenced.place, &fenced.was)
        .map_or(fenced.place, |(place, _)| place);
    plugin
        .contributes
        .blocks
        .iter()
        .flat_map(|one| diagrams::sought_in(body, Seek::Fence(&one.language)))
        .filter(|one| one.at.start < place.at)
        .count()
}

fn open(
    app: &AppHandle,
    session: &Mutex<Session>,
    views: &Views,
    record: &Installed,
    asked: Fenced,
) -> Answer<()> {
    {
        let session = held(session);
        asks_first(
            &session.paths.docs(),
            &session.state,
            &asked.paper.file,
            record,
            (session.config.plugins_mermaid.as_deref(), &asked.language),
        )?;
    }
    let body = viewing::doc_body(app, &asked.paper.file)?;
    let seek = Seek::Fence(&asked.language);
    let found = diagrams::still_sought(&body, seek, asked.place, &asked.was);
    let sitting = found.as_ref().map_or(asked.place.at, |(place, _)| place.at);
    // Two windows on one block would refuse each other's writes.
    let open = viewing::showing(
        views,
        |one| matches!(one, Shown::Block(fenced) if fenced.paper.file == asked.paper.file && fenced.place.at == sitting),
    );
    if let Some(window) = open.and_then(|label| app.get_webview_window(&label)) {
        brought(&window);
        return Ok(());
    }
    let Some((place, found)) = found else {
        return Err(Refusal::about("pieceMoved", asked.paper.title));
    };
    let fenced = Fenced {
        place,
        was: found.source,
        knew: body.into(),
        ..asked
    };
    viewing::open(app, Shown::Block(fenced));
    Ok(())
}

fn known_as(was: &str, said: String) -> String {
    match diagrams::as_read(&said) == diagrams::as_read(was) {
        true => was.to_owned(),
        false => said,
    }
}

fn rewritten(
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

#[allow(clippy::too_many_arguments)]
fn write(
    app: &AppHandle,
    window: &tauri::WebviewWindow,
    session: &Mutex<Session>,
    views: &Views,
    record: &Installed,
    fenced: Fenced,
    now: &str,
    over: Option<String>,
    hand: &Hand,
) -> Answer<Option<String>> {
    let was = over.map_or_else(|| fenced.was.clone(), |said| known_as(&fenced.was, said));
    let talks = crate::plugins::kept::talked::converses(record);
    let put = put(
        session,
        record,
        fenced,
        now,
        was,
        (hand, talks),
        &|_| Ok(()),
    )?;
    let says = put.says.clone();
    put.shown(app, Some(window.label()), views);
    Ok(says)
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

/// `about` hears how the whole document will read, right before it is written.
fn put(
    session: &Mutex<Session>,
    record: &Installed,
    fenced: Fenced,
    now: &str,
    was: String,
    (hand, talks): (&Hand, bool),
    about: &dyn Fn(&str) -> Answer<()>,
) -> Answer<Put> {
    let file = fenced.paper.file.clone();
    let knew = fenced.knew.clone();
    let via = through_plugin(&fenced.plugin);
    let seek = Seek::Fence(&fenced.language);
    {
        let (mut session, alone) = crate::answers::papers::held_alone(session)?;
        if unfinished::left() {
            return Err(Refusal::of("notAllowed"));
        }
        may_change(
            &session.paths.docs(),
            &session.state,
            &file,
            record,
            (session.config.plugins_mermaid.as_deref(), &fenced.language),
            hand.accepted,
        )?;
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
        let told = hand.told(&via, &fenced.paper.title);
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

/// The block this window has open, and whose it is.
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn fenced_of(views: &Views, label: &str) -> Option<Fenced> {
    match viewing::shown_in(views, label).ok()? {
        Shown::Block(fenced) => Some(fenced),
        _ => None,
    }
}

/// The words a plugin holds for a block, written with no window of it needed: `was` is what the block says now.
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn put_drafted(
    session: &Mutex<Session>,
    record: &Installed,
    fenced: Fenced,
    now: &str,
    talks: bool,
    about: &dyn Fn(&str) -> Answer<()>,
) -> Answer<Put> {
    let record = may_write(Some(record.clone()), true)?;
    let hand = Hand::of(Some(&record), false);
    let was = fenced.was.clone();
    put(session, &record, fenced, now, was, (&hand, talks), about)
}

#[cfg(test)]
#[path = "window_test.rs"]
mod tests;
