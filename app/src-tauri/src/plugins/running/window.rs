use std::sync::Mutex;

use tauri::{AppHandle, Manager};
use tisty_markdown::diagrams::{self, Place, Seek};
use tisty_plugin::backing::Backs;
use tisty_plugin::bridge::holds;
use tisty_plugin::fences;
use tisty_plugin::record::Installed;

use crate::plugins::door::blocks::{asks_first, may_change};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::blocks::{BlockWritten, Writing, put};
use crate::plugins::running::bundled::backs_at;
use crate::plugins::running::open::{Opened, listed, record_now};
use crate::plugins::running::unsaved;
use crate::viewing::brought;
use crate::viewing::{self, Fenced, Paper, Shown, Views};
use crate::{Answer, Refusal, Session, UNFINISHED, held};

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
            write(
                &app, &window, &session, &views, &record, fenced, &now, over, false,
            )
        }),
        BlockAsked::Accept { now, over } => UNFINISHED.of_window(window.label(), || {
            let _asked = UNFINISHED.after();
            let fenced = fenced_in(&views, &window)?;
            let record = may_write(granted_now(&session, &approved, &fenced), false)?;
            let open = fenced.clone();
            let written = || {
                write(
                    &app, &window, &session, &views, &record, open, &now, over, true,
                )
            };
            #[cfg(tisty_flag = "plugin_api_next")]
            let written =
                || crate::plugins::kept::drafts::accepting(&app, &record, &fenced, &now, written);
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
    accepted: bool,
) -> Answer<Option<String>> {
    let was = over.map_or_else(|| fenced.was.clone(), |said| known_as(&fenced.was, said));
    let talks = crate::plugins::kept::talked::converses(record);
    let (file, language) = (fenced.paper.file.clone(), fenced.language.clone());
    let writing = Writing {
        told: BlockWritten::told(record, &fenced),
        fenced,
        now,
        was,
        talks,
        may: &|now| {
            let drawn = (now.config.plugins_mermaid.as_deref(), language.as_str());
            let root = now.paths.docs();
            may_change(&root, &now.state, &file, record, drawn, accepted)
        },
        about: &|_| Ok(()),
    };
    let put = put(session, writing)?;
    let says = put.says.clone();
    put.shown(app, Some(window.label()), views);
    Ok(says)
}

#[cfg(test)]
#[path = "window_test.rs"]
mod tests;
