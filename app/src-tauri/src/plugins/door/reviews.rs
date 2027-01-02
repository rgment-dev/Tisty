//! What waits for the person, and their yes and no to it, as the window asks for them.

use std::sync::Mutex;

use serde_json::Value;
use tisty_core::api::documents::awaiting::{Name, Shelf};
use tisty_core::paths::Paths;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::things::{Outcome, Settled, Thing};
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;
use tisty_plugin::watching::REVIEWS;
use ulid::Ulid;

use super::pass::{LETS_IN, again};
use crate::answers::agents_sync;
use crate::plugins::asking::agents::write::{self, Written};
use crate::plugins::asking::letting;
use crate::plugins::asking::reviews::calls::{self, CallShown, Caller};
use crate::plugins::asking::reviews::deciding::{
    self, Picked, ReviewShown, ReviewTold, Seen, gone, named, picks_of, refusal,
};
use crate::plugins::asking::reviews::{judging, leave, made, made_of_draft};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::from_window::only;
use crate::plugins::kept::waiting::laid;
use crate::plugins::kept::{watches, why};
use crate::to_window::{wrote_beyond, wrote_in};
use crate::{Answer, Refusal, Session, held};

/// Who is here under that id, and whether it is on.
fn here(paths: &Paths, approved: &Approved, plugin: &str) -> Option<(Installed, bool)> {
    let on = approved.record(plugin).map(|record| (record, true));
    let there = || tisty_plugin::approved::record(&paths.plugins(), plugin);
    on.or_else(|| there().map(|record| (record, false)))
}

/// Who proposed it, while it is still here.
fn proposer(session: &Mutex<Session>, approved: &Approved, id: Ulid) -> Option<(Installed, bool)> {
    let paths = held(session).paths.clone();
    let mut cards = Shelf::of(&paths).cards().ok()?.into_iter();
    here(&paths, approved, &cards.find(|one| one.id == id)?.by.plugin)
}

#[tauri::command(async)]
pub fn review_shown(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    review: String,
    picks: Option<Vec<Picked>>,
    bared: bool,
) -> Answer<ReviewShown> {
    only(&window, "main")?;
    let id = named(&review)?;
    let record = proposer(&session, &approved, id);
    let mut now = held(&session);
    now.reload()?;
    deciding::shown(
        &now,
        (LETS_IN, record.as_ref()),
        id,
        &picks_of(picks),
        bared,
    )
}

#[tauri::command(async)]
pub fn review_take(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    review: String,
    picks: Option<Vec<Picked>>,
    seen: Seen,
) -> Answer<()> {
    use tauri::Manager;
    only(&window, "main")?;
    let id = named(&review)?;
    let record = proposer(&session, &approved, id);
    let stirred = {
        let mut now = held(&session);
        now.reload()?;
        deciding::taken(
            &mut now,
            (LETS_IN, record.as_ref()),
            id,
            &picks_of(picks),
            &seen,
        )?
    };
    let app = window.app_handle();
    if let Some(stirred) = stirred {
        wrote_in(app, stirred);
    }
    wrote_beyond(app);
    watches::moved(app, REVIEWS, None);
    Ok(())
}

#[tauri::command(async)]
pub fn review_leave(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    review: String,
    print: String,
) -> Answer<()> {
    use tauri::Manager;
    only(&window, "main")?;
    let now = held(&session);
    match review.parse() {
        Ok(Name::Called(id)) => calls::left(&now, id, &print)?,
        _ => deciding::left(&now, named(&review)?, &print)?,
    }
    drop(now);
    watches::moved(window.app_handle(), REVIEWS, None);
    Ok(())
}

/// What a plugin is told of it once the window where the person decides is closed. `doc` is what came out of a draft.
#[tauri::command(async)]
pub fn plugin_review_made(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
    review: String,
    doc: Option<String>,
) -> Answer<Vec<Thing>> {
    only(&window, "main")?;
    let record = approved.record(&id).ok_or_else(gone)?;
    let Some(pass) = judging(LETS_IN, &record) else {
        return Ok(Vec::new());
    };
    let now = held(&session);
    let things = match doc {
        Some(file) => made_of_draft(&now, &pass, &review, &file),
        None => made(&now, &pass, &review),
    };
    things.map_err(refusal)
}

#[tauri::command(async)]
pub fn reviews_told(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    doc: Option<String>,
    folder: Option<String>,
) -> Answer<Vec<ReviewTold>> {
    only(&window, "main")?;
    let folder = folder
        .map(|at| at.parse().map_err(|_| Refusal::of("noSuchFolder")))
        .transpose()?;
    let now = held(&session);
    let here = |id: &str| here(&now.paths, &approved, id).map(|(record, _)| record);
    deciding::told(&now, here, doc.as_deref(), folder)
}

/// Whoever left it, and whether it is on.
fn caller_of(session: &Mutex<Session>, approved: &Approved, id: Ulid) -> Option<(Installed, bool)> {
    let now = held(session);
    let plugin = Shelf::of(&now.paths).call(id)?.by.plugin;
    let on = approved.record(&plugin).map(|record| (record, true));
    let there = || tisty_plugin::approved::record(&now.paths.plugins(), &plugin);
    on.or_else(|| there().map(|record| (record, false)))
}

fn as_caller(found: Option<&(Installed, bool)>) -> Caller<'_> {
    match found {
        Some((record, true)) => Caller::On(record),
        Some((record, false)) => Caller::Off(record),
        None => Caller::Gone,
    }
}

/// The window sends here what it has no hand of the person for: Tisty, not the window, says whether it may wait.
#[tauri::command(async)]
pub fn plugin_call_left(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
    method: String,
    args: Value,
) -> Result<Settled, Fault> {
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    let method = Method::named(&method)
        .filter(|one| write::waits(*one))
        .ok_or(Refused::Unknown)?;
    let pass = again(&record)(method)?;
    let done = leave(&session, &pass, method, &args).map_err(why::told_out)?;
    if done.answer == Outcome::Waiting {
        laid(&app);
    }
    Ok(done)
}

#[tauri::command(async)]
pub fn call_shown(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    review: String,
) -> Answer<Option<CallShown>> {
    use tauri::Manager;
    only(&window, "main")?;
    let id = calls::id_of(&review)?;
    let found = caller_of(&session, &approved, id);
    let (homes, here) = (agents_sync::homes()?, agents_sync::here());
    let shown = calls::asked(
        &session,
        (LETS_IN, as_caller(found.as_ref())),
        (&homes, &here),
        id,
    )?;
    if shown.is_none() {
        laid(window.app_handle());
    }
    Ok(shown)
}

#[tauri::command(async)]
pub fn call_take(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    review: String,
    ticket: String,
) -> Answer<Written> {
    use tauri::Manager;
    only(&window, "main")?;
    let id = calls::id_of(&review)?;
    let found = caller_of(&session, &approved, id);
    let _asked = crate::UNFINISHED.after();
    if let Some((record, true)) = &found {
        letting::allowed_now(&session, record).map_err(|why| Refusal::of(why::undone(why)))?;
    }
    let (homes, here) = (agents_sync::homes()?, agents_sync::here());
    let written = calls::taken(
        &session,
        (LETS_IN, as_caller(found.as_ref())),
        (&homes, &here),
        id,
        &ticket,
    )?;
    wrote_beyond(window.app_handle());
    laid(window.app_handle());
    Ok(written)
}
