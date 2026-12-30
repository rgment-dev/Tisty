use serde_json::Value;
use tisty_markdown::Stretch;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::texts::{MOST_DRAWN_CHARACTERS, TextDrawn, TextsDraw, TextsOpenLink};
use tisty_plugin::calls::{Call, Fault, Refused, read};
use tisty_plugin::record::Installed;

use super::Asked;
use crate::plugin_bridge::{Approved, admitted, json, why};

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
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
    if html.len() > MOST_DRAWN_CHARACTERS {
        return Err(Refused::TooBig.into());
    }
    Ok(json(&TextDrawn { html })?)
}

fn led(record: &Installed, args: &Value) -> Result<String, Fault> {
    let method = Method::named(TextsOpenLink::NAME).ok_or(Refused::Unknown)?;
    admitted(record, method)?;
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
    led(&record, &args).map_err(why::told_out)
}

#[cfg(test)]
#[path = "texts_test.rs"]
mod tests;
