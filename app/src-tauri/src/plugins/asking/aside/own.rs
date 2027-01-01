//! What plugins took out of the files of the person, for them to see and give back by themselves, with the plugin or
//! without it.

use std::sync::Mutex;

use serde::Serialize;
use tauri::Manager;
use tisty_core::Paths;
use tisty_core::api::sharing::veiled::VeilKey;
use tisty_core::api::syncing::aside::{self, Aside, Awake, Why};
use tisty_core::api::syncing::mirror::Book;
use tisty_plugin::calls::Refused;
use tisty_plugin::record::Installed;
use tisty_plugin::watching::FILES;

use super::{not_done, seen};
use crate::plugins::asking::changed::Looked;
use crate::plugins::kept::approved::records;
use crate::plugins::kept::from_window::{main_or_any_setup, main_or_its_own};
use crate::plugins::kept::placed::reading::covered_as_read;
use crate::plugins::kept::placed::standing::shown as written;
use crate::plugins::kept::set_aside::{Now, awake, copies, inside_of, one_at_a_time, refused};
use crate::plugins::kept::synced::whose;
use crate::plugins::kept::watches::moved;
use crate::{Answer, Refusal, Session};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    pub aside: String,
    /// The plugin that took it out, by its id.
    pub plugin: String,
    pub at: String,
    /// Its words, with any secret covered.
    pub says: Option<String>,
    pub aside_at: String,
}

/// Those of one plugin, or with none, those whose plugin is not here any more.
fn of(paths: &Paths, records: &[Installed], plugin: Option<&str>) -> Result<Vec<Kept>, Refused> {
    let mine = |one: &Aside| {
        let by = records.iter().find(|record| whose(record) == one.whose);
        by.map(|record| record.id.as_str()) == plugin
    };
    let all = aside::all(&paths.asides(), &awake).map_err(refused)?;
    let all: Vec<Aside> = all.into_iter().flatten().filter(mine).collect();
    if all.is_empty() {
        return Ok(Vec::new());
    }
    let key = VeilKey::here(&paths.private()).map_err(|_| Refused::Failed)?;
    let told = |one: Aside| {
        let inside = inside_of(&one).unwrap_or_default();
        let from = (
            one.whose.plugin.as_str(),
            one.place.as_str(),
            inside.as_str(),
        );
        Kept {
            at: written(&one.at),
            says: one.covered(|text| covered_as_read(&key, from, text)),
            aside_at: one.when.to_string(),
            plugin: one.whose.plugin.clone(),
            aside: one.id,
        }
    };
    Ok(all.into_iter().map(told).collect())
}

/// How its file would read with it again, or nothing when it says it already and there is nothing to give back.
fn look(
    paths: &Paths,
    book: &Book,
    id: &str,
    awake: Awake<'_>,
) -> Result<Option<(Aside, aside::Asked, Looked)>, Refused> {
    let one = aside::one(&paths.asides(), id, awake).map_err(refused)?;
    if !awake(&one.at) {
        return Err(Refused::NotRunning);
    }
    let change = match aside::back(book, &one) {
        Err(Why::Already) => {
            aside::forget(&paths.asides(), id).map_err(refused)?;
            return Ok(None);
        }
        told => told.map_err(refused)?,
    };
    let does = match change.there {
        true => "gives",
        false => "givesElsewhere",
    };
    let looked = seen(id, does, &one.at, &change);
    Ok(Some((one, change, looked)))
}

fn back(paths: &Paths, book: &Book, (id, print): (&str, &str), awake: Awake<'_>) -> Answer<()> {
    let _one = one_at_a_time();
    let Some((one, change, looked)) = look(paths, book, id, awake).map_err(|why| not_done(&why))?
    else {
        return Ok(());
    };
    match looked {
        Looked::Ask { print: now, .. } if now == print => {}
        _ => return Err(Refusal::of("pieceChanged")),
    }
    aside::put_back(&paths.asides(), &copies(paths), &one, &change)
        .map_err(|why| not_done(&refused(why)))
}

#[tauri::command(async)]
pub fn plugin_asides(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    id: Option<String>,
) -> Answer<Vec<Kept>> {
    match &id {
        Some(id) => main_or_its_own(&window, id)?,
        None => main_or_any_setup(&window)?,
    }
    let paths = crate::held(&app.state::<Mutex<Session>>()).paths.clone();
    let records = records(&paths.plugins());
    of(&paths, &records, id.as_deref()).map_err(|_| Refusal::of("unwritable"))
}

#[tauri::command(async)]
pub fn plugin_aside_look(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    aside: String,
) -> Answer<Option<Looked>> {
    main_or_any_setup(&window)?;
    let now = Now::of(&app.state::<Mutex<Session>>());
    let told = now
        .book()
        .and_then(|book| look(&now.paths, &book, &aside, &awake))
        .map_err(|why| not_done(&why))?;
    if told.is_none() {
        moved(&app, FILES, None);
    }
    Ok(told.map(|(_, _, looked)| looked))
}

/// The person's yes to give it back, to the change they were shown and to no other.
#[tauri::command(async)]
pub fn plugin_aside_back(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    aside: String,
    print: String,
) -> Answer<()> {
    main_or_any_setup(&window)?;
    let _asked = crate::UNFINISHED.after();
    let now = Now::of(&app.state::<Mutex<Session>>());
    let book = now.book().map_err(|why| not_done(&why))?;
    back(&now.paths, &book, (&aside, &print), &awake)?;
    moved(&app, FILES, None);
    Ok(())
}

#[cfg(test)]
#[path = "own_test.rs"]
mod tests;
