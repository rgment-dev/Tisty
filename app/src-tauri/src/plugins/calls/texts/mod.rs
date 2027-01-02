use serde_json::Value;
use tisty_markdown::Stretch;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::texts::{MOST_DRAWN_CHARACTERS, TextDrawn, TextsDraw, TextsOpenLink};
use tisty_plugin::calls::things::{Opened, Outcome};
use tisty_plugin::calls::{Call, Fault, Refused, json, read};
use tisty_plugin::record::Installed;
use url::Url;

use crate::plugin_bridge::agents::again;
use crate::plugins::Pass;
use crate::plugins::asking::called::Called;
use crate::plugins::asking::opening::{Stands, at_ease, shown_first};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::calls::Calls;
use crate::plugins::kept::why;

pub fn answer(asked: &Called<'_>) -> Result<Value, Fault> {
    match asked.door.name {
        TextsDraw::NAME => drawn(asked.args),
        // The window answers it: only it knows what the person pressed.
        _ => Err(Refused::Unknown.into()),
    }
}

// The words alone: nothing of what they name is looked for, so the plugin learns nothing by naming it.
fn drawn(args: &Value) -> Result<Value, Fault> {
    let TextsDraw { text } = read(args)?;
    let doc = tisty_markdown::read(text.as_str());
    let whole = 0..doc.text().len();
    let html = Stretch::of(&doc, whole)
        .map(|one| one.html())
        .unwrap_or_default();
    if html.chars().count() > MOST_DRAWN_CHARACTERS {
        return Err(Refused::TooBig.into());
    }
    Ok(json(&TextDrawn { html })?)
}

fn opens(record: &Installed) -> Result<Pass, Refused> {
    let method = Method::named(TextsOpenLink::NAME).ok_or(Refused::Unknown)?;
    again(record)(method)
}

fn led(args: &Value) -> Result<String, Fault> {
    let TextsOpenLink { text, link } = read(args)?;
    usize::try_from(link)
        .ok()
        .and_then(|at| tisty_markdown::link_at(text.as_str(), at))
        .ok_or_else(|| Refused::Missing.into())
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
    led(&args).map_err(why::told_out)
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
    at_ease(app, &calls, &call, (opens(&record)?, args), followed).await
}

fn followed(
    app: &tauri::AppHandle,
    pass: &Pass,
    args: &Value,
    left: &dyn Fn() -> bool,
) -> Result<Opened, Fault> {
    use tauri::Manager;
    let to = web(&led(args)?).ok_or(Refused::Missing)?;
    let approved = app.state::<Approved>();
    let gone = || left() || !pass.stands(&approved);
    let answer = match shown_first(app, pass, (to, Stands::InItsText), &gone)? {
        true => Outcome::Done,
        false => Outcome::Declined,
    };
    Ok(Opened { answer })
}

// An address of Tisty is one more way to name a document, never one to hand to the browser.
fn web(to: &str) -> Option<Url> {
    let to = Url::parse(to.trim()).ok()?;
    matches!(to.scheme(), "http" | "https" | "mailto").then_some(to)
}

#[cfg(test)]
#[path = "texts_test.rs"]
mod tests;
