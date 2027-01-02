//! A link the person pressed in what a plugin shows, of a document or of a text of its own.

use std::sync::Mutex;

use serde_json::Value;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::texts::TextsOpenLink;
use tisty_plugin::calls::things::Opened;
use tisty_plugin::calls::{Call, Fault, Refused};
use tisty_plugin::record::Installed;

use super::pass::again;
use crate::Session;
use crate::plugins::Pass;
use crate::plugins::asking::opening::at_ease;
use crate::plugins::asking::words::Words;
use crate::plugins::calls::links::followed as links;
use crate::plugins::calls::texts;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::calls::Calls;
use crate::plugins::kept::why;

#[tauri::command(async)]
pub fn plugin_link(
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
    args: Value,
) -> Result<links::Aimed, Fault> {
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    let (state, docs) = links::now_of(&session);
    let pass = again(&record)(Method::DocsGet)?;
    let words = Words::of(&session, &pass);
    links::aimed(&state, &docs, &pass, Some(&words), &args).map_err(why::told_out)
}

/// Opens in the browser the link a plugin named.
#[tauri::command]
pub async fn plugin_follow(
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    calls: tauri::State<'_, Calls>,
    id: String,
    call: String,
    args: Value,
) -> Result<(), Fault> {
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    let pass = again(&record)(Method::DocsGet)?;
    at_ease(app, &calls, &call, (pass, args), links::followed).await
}

/// Whether that plugin still reads a document, and the document still links to that address.
#[tauri::command(async)]
pub fn plugin_cites(
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
    doc: String,
    to: String,
) -> Result<(), Fault> {
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    let (state, docs) = links::now_of(&session);
    let pass = again(&record)(Method::DocsDraw)?;
    let words = Words::of(&session, &pass);
    links::still_cites(&state, &docs, &pass, Some(&words), (&doc, &to)).map_err(why::told_out)
}

fn opens(record: &Installed) -> Result<Pass, Refused> {
    let method = Method::named(TextsOpenLink::NAME).ok_or(Refused::Unknown)?;
    again(record)(method)
}

/// Where a link of a text of the plugin leads, told to the window alone.
#[tauri::command(async)]
pub fn plugin_text_link(
    approved: tauri::State<'_, Approved>,
    id: String,
    args: Value,
) -> Result<String, Fault> {
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    opens(&record)?;
    texts::led(&args).map_err(why::told_out)
}

/// Opens in the browser a link of a text of the plugin, which the person sees whole first: they never wrote it.
#[tauri::command]
pub async fn plugin_text_follow(
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    calls: tauri::State<'_, Calls>,
    id: String,
    call: String,
    args: Value,
) -> Result<Opened, Fault> {
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    at_ease(app, &calls, &call, (opens(&record)?, args), texts::followed).await
}
