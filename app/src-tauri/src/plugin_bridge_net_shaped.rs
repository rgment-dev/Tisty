//! An answer in the form a plugin asked for, so no plugin has to know the format. What the web says is given as it is:
//! only the key that went with the request is hidden in it, before its letters are read and again once it is opened.

use std::sync::TryLockError;

use reqwest::header::{CONTENT_ENCODING, CONTENT_TYPE};
use serde_json::Map;
use tisty_core::api::documents::arriving;
use tisty_core::api::sharing::shaped as values;
use tisty_core::api::tasks::ics;
use tisty_plugin::calls::files::FileContent;
use tisty_plugin::calls::network::AnswerForm;

use super::*;
use crate::plugin_files::event;

/// One letter in so many that is none, and it is no text.
const FEW: usize = 100;
/// Opened into another form it takes many times its size.
const OPENED_AT_MOST: usize = 8 * 1024 * 1024;
/// Under what the window takes, with room for the rest of the answer.
const WRITTEN_AT_MOST: usize = 30_000_000;
/// One at a time in the whole of Tisty, for what each one takes.
static OPENING: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy)]
pub struct From<'a> {
    pub url: &'a Url,
    pub headers: &'a HeaderMap,
}

/// None when it does not come in that form.
pub async fn shaped(
    form: AnswerForm,
    from: From<'_>,
    bytes: &[u8],
    hidden: Option<&Hidden>,
) -> Option<FileContent> {
    // Nobody looks inside it, and whoever opens it would find the secret there.
    if hidden.is_some() && from.headers.contains_key(CONTENT_ENCODING) {
        return None;
    }
    // Before its letters are read too: read by others than its own, a secret would pass for something else.
    let bytes = match hidden {
        Some(hidden) => hidden.out_of_bytes(bytes.to_vec()),
        None => bytes.to_vec(),
    };
    if form == AnswerForm::Bytes {
        let bytes = BASE64_STANDARD.encode(bytes);
        return Some(FileContent::Bytes { bytes });
    }
    let told = |said: String| match hidden {
        Some(hidden) => hidden.out_of(said),
        None => said,
    };
    let text = told(read(from.headers, bytes).await?);
    match form {
        _ if text.len() > LONGEST_FETCHED => None,
        AnswerForm::Text => Some(FileContent::Text { text }),
        _ if text.len() > OPENED_AT_MOST => None,
        _ => {
            let ending = ending(from, &text);
            // Waited for this way, a call that is stopped or out of time still ends.
            let _alone = loop {
                match OPENING.try_lock() {
                    Ok(one) => break one,
                    Err(TryLockError::Poisoned(one)) => break one.into_inner(),
                    Err(TryLockError::WouldBlock) => tokio::time::sleep(GLANCE).await,
                }
            };
            let content = opened(form, &ending, text, &told)?;
            match (&content, hidden) {
                (FileContent::Markdown { text }, Some(hidden)) if hidden.shows_in(text) => None,
                _ => Some(content),
            }
        }
    }
}

/// Its words, by the letters the site says it is written in.
async fn read(headers: &HeaderMap, bytes: Vec<u8>) -> Option<String> {
    let mut again = tauri::http::Response::new(bytes);
    if let Some(kind) = headers.get(CONTENT_TYPE) {
        again.headers_mut().insert(CONTENT_TYPE, kind.clone());
    }
    let text = reqwest::Response::from(again).text().await.ok()?;
    let quiet = |one: char| one.is_control() && !"\t\n\r\x0c\x1b".contains(one);
    let none = |one: &char| quiet(*one) || *one == char::REPLACEMENT_CHARACTER;
    (text.chars().filter(none).count() * FEW <= text.chars().count()).then_some(text)
}

/// What a file of that would end in: by what the site says it is, by its address, or by how it begins.
fn ending(from: From<'_>, text: &str) -> String {
    let said = from.headers.get(CONTENT_TYPE);
    let said = said.and_then(|one| one.to_str().ok()).unwrap_or_default();
    let said = said.split(';').next().unwrap_or_default();
    let known = match said.trim().to_ascii_lowercase().as_str() {
        "text/html" | "application/xhtml+xml" => "html",
        "application/json" | "text/json" => "json",
        "application/jsonl"
        | "application/ndjson"
        | "application/x-ndjson"
        | "application/x-jsonlines" => "jsonl",
        "application/toml" => "toml",
        "application/xml" | "text/xml" => "xml",
        said if said.ends_with("+json") => "json",
        said if said.ends_with("+xml") => "xml",
        _ => "",
    };
    if !known.is_empty() {
        return known.to_owned();
    }
    let last = from.url.path().rsplit('/').next().unwrap_or_default();
    if let Some((_, ending)) = last.rsplit_once('.')
        && ["html", "htm", "json", "jsonl", "toml", "xml", "md"]
            .iter()
            .any(|one| one.eq_ignore_ascii_case(ending))
    {
        return ending.to_ascii_lowercase();
    }
    let begins: String = text.trim_start().chars().take(14).collect();
    let begins = begins.to_ascii_lowercase();
    match begins.starts_with("<!doctype html") || begins.starts_with("<html") {
        true => "html",
        false => "json",
    }
    .to_owned()
}

fn opened(
    form: AnswerForm,
    ending: &str,
    text: String,
    told: &dyn Fn(String) -> String,
) -> Option<FileContent> {
    match form {
        AnswerForm::Markdown => {
            let text = match ending {
                "html" | "htm" => told(arriving::from_html_that_fits(&text)?),
                _ => text,
            };
            Some(FileContent::Markdown { text })
        }
        AnswerForm::Events => {
            let calendar = ics::read(&text).ok()?;
            let days = ics::days(&calendar, &jiff::ZonedDateTime::now())?;
            let items = days.into_iter().map(|mut day| {
                let said = [&mut day.id, &mut day.title, &mut day.place, &mut day.text];
                for one in said {
                    *one = told(std::mem::take(one));
                }
                event(day)
            });
            let items = items.collect();
            fits(FileContent::Events { items })
        }
        AnswerForm::Data => {
            let value = values::bare(&text, ending).ok()?;
            let value = covered(value, told);
            fits(FileContent::Data { value })
        }
        AnswerForm::Text | AnswerForm::Bytes => None,
    }
}

fn fits(content: FileContent) -> Option<FileContent> {
    let written = serde_json::to_string(&content).ok()?;
    (written.len() <= WRITTEN_AT_MOST).then_some(content)
}

/// A secret behind an escape shows only once it is read.
fn covered(value: Value, told: &dyn Fn(String) -> String) -> Value {
    match value {
        Value::String(said) => Value::String(told(said)),
        Value::Array(all) => all.into_iter().map(|one| covered(one, told)).collect(),
        Value::Object(all) => {
            let all = all
                .into_iter()
                .map(|(name, one)| (told(name), covered(one, told)));
            Value::Object(all.collect::<Map<_, _>>())
        }
        one => one,
    }
}

#[cfg(test)]
#[path = "plugin_bridge_net_shaped_test.rs"]
mod tests;
