//! The last notice of each plugin and of each mirror, and what keeps one from being shown.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use jiff::civil::Date;
use serde::Serialize;
use tauri::{AppHandle, Manager};
use tisty_core::text::title_said;
use tisty_plugin::calls::{Ask, By, Lacks, Refused};
use ulid::Ulid;

use crate::platform::{Current, Notices, Shows};
use crate::{Session, held, native};

const NOTIFICATIONS: &str = "notifications";
pub const APART: Duration = Duration::from_secs(30);
const MOST_A_DAY: u32 = 30;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "id", rename_all = "lowercase")]
pub enum Opens {
    Task(String),
    Doc(String),
    View(String),
}

/// Where a press on the last one leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Leads {
    Plugin(Option<Opens>),
    Mirror { plugin: String, mirror: String },
}

fn lacking(quiet: bool, shows: impl FnOnce() -> Shows) -> Option<Lacks> {
    let lacks = |by, ask| {
        Some(Lacks {
            by,
            permission: NOTIFICATIONS,
            ask,
        })
    };
    if quiet {
        return lacks(By::Person, Ask::Settings);
    }
    match shows() {
        Shows::Yes => None,
        Shows::Off => lacks(By::System, Ask::Settings),
        Shows::Unasked => lacks(By::System, Ask::Now),
    }
}

pub fn unasked(lacks: Lacks) -> bool {
    lacks.by == By::System && lacks.ask == Ask::Now
}

/// Whether the person lets Tisty tell them things on the screen.
pub fn on_screen(muted: &[String]) -> bool {
    !muted.iter().any(|one| one == "screen")
}

pub fn lacking_now(app: &AppHandle) -> Option<Lacks> {
    let quiet = {
        let session = app.state::<Mutex<Session>>();
        !on_screen(held(&session).config.muted())
    };
    lacking(quiet, || match crate::waking::off_the_machine() {
        true => Shows::Off,
        false => Current.shows(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Last {
    id: Ulid,
    at: Instant,
    day: Date,
    times: u32,
    leads: Leads,
}

static LAST: Mutex<BTreeMap<String, Last>> = Mutex::new(BTreeMap::new());

// `key` is the plugin, or one of its mirrors: what Tisty says of those spends none of what the plugin may say.
pub fn noted(
    key: &str,
    leads: Leads,
    now: Instant,
    today: Date,
) -> Result<(Ulid, Option<Last>), Refused> {
    let mut all = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    let times = match all.get(key) {
        Some(last) if now.saturating_duration_since(last.at) < APART => return Err(Refused::Busy),
        Some(last) if last.day == today => last.times,
        _ => 0,
    };
    if times >= MOST_A_DAY {
        return Err(Refused::Full);
    }
    let id = Ulid::generate();
    let last = Last {
        id,
        at: now,
        day: today,
        times: times + 1,
        leads,
    };
    Ok((id, all.insert(key.to_owned(), last)))
}

pub fn unnoted(key: &str, before: Option<Last>) {
    let mut all = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    match before {
        Some(before) => all.insert(key.to_owned(), before),
        None => all.remove(key),
    };
}

pub fn heading(lang: &str, name: &str) -> String {
    native::with(lang, "pluginNotice", &[("name", &title_said(name))])
}

/// Where a press on the last one of `key` leads.
pub fn leads(key: &str) -> Option<Leads> {
    let all = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    all.get(key).map(|last| last.leads.clone())
}

/// Each one that showed any, by its key.
pub fn told() -> Vec<String> {
    let all = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    all.keys().cloned().collect()
}

pub fn whose(said: &str) -> Option<String> {
    let link = url::Url::parse(said.trim()).ok()?;
    if link.scheme() != "tisty" || link.host_str() != Some("notice") {
        return None;
    }
    let (_, id) = link.query_pairs().find(|(name, _)| name == "id")?;
    let id: Ulid = id.parse().ok()?;
    let all = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    all.iter()
        .find(|(_, last)| last.id == id)
        .map(|(plugin, _)| plugin.clone())
}

#[cfg(test)]
#[path = "notices_test.rs"]
mod tests;
