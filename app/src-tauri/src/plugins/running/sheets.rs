//! The sheet a document opens in, and what the person chooses among the plugins that bring one.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use tisty_core::State;
use tisty_core::api::documents::diary::month_of;
use tisty_core::api::documents::docs;
use tisty_core::api::documents::entries::By;
use tisty_core::api::syncing::holes;
use tisty_core::model::Kept;
use tisty_markdown::front;
use tisty_plugin::bridge::unlocks;
use tisty_plugin::calls::sheets::{SheetChanged as Told, SheetParent};
use tisty_plugin::keeping::{CHOSEN, Chosen};
use tisty_plugin::sheets::owner_of;

use crate::answers::brainstorming::made_anew;
use crate::plugins::door::reach::{doc_judged, doc_reached, doc_writable};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::from_window::only_main;
use crate::plugins::kept::sheets::{
    CARD, Rowed, Sheets, WRITES, Way, kinds_of, only_reads, shown_kinds,
};
use crate::{Answer, Refusal, Session, held};

const READS: &str = "docs.read";

static CHOOSING: Mutex<()> = Mutex::new(());

fn write(chosen: &Chosen, private: &Path) -> tisty_core::Result<()> {
    std::fs::create_dir_all(private)?;
    let bytes = serde_json::to_vec_pretty(chosen)?;
    tisty_core::store::write_atomic(&private.join(CHOSEN), &bytes)
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Mounted {
    plugin: String,
    kind: String,
    entry: String,
    sheet: Told,
}

impl Sheets {
    pub fn for_doc(
        &self,
        approved: &Approved,
        chosen: &Chosen,
        root: &Path,
        state: &State,
        kept: &Kept,
        today: jiff::civil::Date,
    ) -> Option<Mounted> {
        let (record, sheet) = shown_kinds(root, state, kept)
            .into_iter()
            .find_map(|kind| self.shown_by(approved, chosen, &kind))?;
        let others = owner_of(&sheet.kind) != Some(&record.id);
        let shut = state.shut(kept.id) || state.held_away(kept);
        let held_back = shut && !unlocks(&record);
        let reached = |permission| doc_judged(state, &record, kept, permission, held_back);
        if !reached(READS) || (others && !only_reads(&record) && !reached(WRITES)) {
            return None;
        }
        let above = kept.page_of.and_then(|up| state.docs.get(&up));
        let book = above.filter(|up| doc_reached(state, &record, up));
        let writable = !shut && doc_writable(state, &record, kept);
        let next = record.speaks_next();
        let current = (next
            && By::of(&sheet.kind, "") == By::Days
            && month_of(state, kept) == Some((today.year(), today.month())))
        .then(|| today.to_string());
        Some(Mounted {
            plugin: record.id,
            kind: sheet.kind,
            entry: sheet.entry,
            sheet: Told {
                doc: kept.file.clone(),
                title: kept.title.clone(),
                page_of_title: book.and_then(|up| up.title.clone()),
                parent: book.filter(|_| next).map(|up| SheetParent {
                    id: up.file.clone(),
                    title: up.title.clone(),
                }),
                current,
                today: today.to_string(),
                writable,
            },
        })
    }
}

#[tauri::command(async)]
pub fn plugin_sheet_ways(
    session: tauri::State<'_, Mutex<Session>>,
    sheets: tauri::State<'_, Sheets>,
    approved: tauri::State<'_, Approved>,
) -> Vec<Way> {
    let private = held(&session).paths.private();
    sheets.ways(&approved, &Chosen::read(&private))
}

#[tauri::command(async)]
pub fn plugin_sheet_rows(
    session: tauri::State<'_, Mutex<Session>>,
    sheets: tauri::State<'_, Sheets>,
    approved: tauri::State<'_, Approved>,
) -> Vec<Rowed> {
    let private = held(&session).paths.private();
    sheets.rows(&approved, &Chosen::read(&private))
}

/// Opens the document of a type, made with that title where the person has none yet.
#[tauri::command(async)]
pub fn plugin_sheet_begun(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    sheets: tauri::State<'_, Sheets>,
    approved: tauri::State<'_, Approved>,
    kind: String,
    title: String,
) -> Answer<String> {
    only_main(&window)?;
    let private = held(&session).paths.private();
    let rows = sheets.rows(&approved, &Chosen::read(&private));
    if !rows.iter().any(|one| one.kind == kind) {
        return Err(Refusal::of("notAllowed"));
    }
    begun(&mut held(&session), &kind, &title)
}

fn begun(session: &mut Session, kind: &str, title: &str) -> Answer<String> {
    if owner_of(kind).is_none() {
        return Err(Refusal::of("notAllowed"));
    }
    let root = session.paths.docs();
    let state = &session.state;
    let mine = |kept: &&Kept| kept.page_of.is_none() && !kept.guest && !state.held_away(kept);
    let away = |kept: &Kept| docs::resolve(&root, &kept.file).is_ok_and(|at| holes::a_hole(&at));
    let mut papers: Vec<_> = state.papers().filter(mine).collect();
    papers.sort_by_key(|kept| kept.id);
    let read = papers.iter().find(|kept| {
        kinds_of(state, kept).iter().any(|one| one == kind)
            && (away(kept) || docs::read(&root, &kept.file).is_ok())
    });
    // One whose marks nobody read yet may be of this type too, but none is pulled down to find out.
    let unread = || {
        papers.iter().find(|kept| {
            kept.kinds.is_none()
                && !away(kept)
                && docs::read(&root, &kept.file)
                    .is_ok_and(|body| front::kinds(&body).iter().any(|one| one == kind))
        })
    };
    if let Some(kept) = read.or_else(unread) {
        return Ok(kept.file.clone());
    }
    made_anew(session, &format!("---\nkind: {kind}\n---\n\n# {title}\n\n"))
}

#[tauri::command(async)]
pub fn plugin_sheet_choose(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    sheets: tauri::State<'_, Sheets>,
    approved: tauri::State<'_, Approved>,
    kind: String,
    plugin: Option<String>,
) -> Answer<Vec<Way>> {
    only_main(&window)?;
    let private = held(&session).paths.private();
    chose(&private, &sheets, &approved, &kind, plugin)
}

fn chose(
    private: &Path,
    sheets: &Sheets,
    approved: &Approved,
    kind: &str,
    plugin: Option<String>,
) -> Answer<Vec<Way>> {
    let offered: BTreeSet<String> = sheets
        .offers(approved, kind)
        .into_iter()
        .map(|one| one.plugin)
        .collect();
    if offered.is_empty() || plugin.as_ref().is_some_and(|id| !offered.contains(id)) {
        return Err(Refusal::of("notAllowed"));
    }
    let _one = CHOOSING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut chosen = Chosen::read(private);
    chosen.kinds.insert(kind.to_owned(), plugin);
    chosen.answered.insert(kind.to_owned());
    chosen
        .told
        .entry(kind.to_owned())
        .or_default()
        .extend(offered);
    write(&chosen, private)?;
    Ok(sheets.ways(approved, &chosen))
}

#[tauri::command(async)]
pub fn plugin_sheet_told(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    sheets: tauri::State<'_, Sheets>,
    approved: tauri::State<'_, Approved>,
    kind: String,
) -> Answer<()> {
    only_main(&window)?;
    let private = held(&session).paths.private();
    settled(&private, &sheets, &approved, &kind)
}

fn settled(private: &Path, sheets: &Sheets, approved: &Approved, kind: &str) -> Answer<()> {
    let _one = CHOOSING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut chosen = Chosen::read(private);
    let was = chosen.clone();
    let ways = sheets.ways(approved, &was);
    if let Some(way) = ways.into_iter().find(|one| one.kind == kind) {
        // With one it had not seen the person was asked, and this is their answer.
        if !way.fresh.is_empty() {
            chosen.answered.insert(way.kind.clone());
        }
        let told = chosen.told.entry(way.kind.clone()).or_default();
        told.extend(way.others);
        told.extend(way.plugin.clone());
        // Leaving out the card of another is no word on the one of whoever the type is of, which may come later.
        if way.plugin.is_some() || !way.kind.starts_with(CARD) {
            chosen.kinds.entry(way.kind).or_insert(way.plugin);
        }
    }
    if chosen != was {
        write(&chosen, private)?;
    }
    Ok(())
}

#[tauri::command(async)]
pub fn plugin_sheet(
    session: tauri::State<'_, Mutex<Session>>,
    sheets: tauri::State<'_, Sheets>,
    approved: tauri::State<'_, Approved>,
    file: String,
) -> Option<Mounted> {
    let (state, private, root) = {
        let now = held(&session);
        (
            std::sync::Arc::clone(&now.state),
            now.paths.private(),
            now.paths.docs(),
        )
    };
    let kept = state.papers().find(|kept| kept.file == file)?;
    let today = jiff::ZonedDateTime::now().date();
    sheets.for_doc(
        &approved,
        &Chosen::read(&private),
        &root,
        &state,
        kept,
        today,
    )
}

#[cfg(test)]
#[path = "sheets_test.rs"]
mod tests;
