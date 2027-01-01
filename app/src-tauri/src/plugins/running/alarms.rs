//! Each time that comes is told to the page of the plugin that asked for it, and the person sees and turns off its alarms.

use std::time::Instant;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde::Serialize;
use tauri::Manager;
use tisty_core::text::{one_line, plainly};
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::clock::OWN;
use tisty_plugin::manifest::hidden_or_reordering;
use tisty_plugin::watching::CLOCK;
use tisty_session::alarms::{Book, Every, Standing};

use crate::plugins::kept::alarms::{told, with};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::watches;
use crate::plugins::running::setup;
use crate::to_window::ToWindow;
use crate::{Answer, Refusal};

const TO: &str = "main";

/// An alarm as Settings shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shown {
    pub alarm: String,
    /// Its name with nothing hidden in it.
    pub said: String,
    pub every: Option<Every>,
    pub next: Option<String>,
    pub off: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Listing {
    pub alarms: Vec<Shown>,
    /// Some could not be read, and will not ring.
    pub lost: bool,
}

impl From<Standing> for Shown {
    fn from(one: Standing) -> Self {
        Self {
            said: plainly(&one_line(&one.alarm))
                .chars()
                .filter(|one| !hidden_or_reordering(*one))
                .collect(),
            alarm: one.alarm,
            every: one.every,
            next: one.next.map(told),
            off: one.off,
        }
    }
}

/// Tells each open plugin the times that came, and looks at no other.
pub fn round(app: &tauri::AppHandle) {
    if app.get_webview_window(TO).is_none() {
        return;
    }
    let approved = app.state::<Approved>();
    let may = |id: &str| approved.record(id).is_some_and(|one| holds(&one, OWN));
    let now = (Timestamp::now(), &TimeZone::system());
    let rung = with(app, |kept| kept.comes(now, Instant::now(), may));
    for rang in rung {
        watches::moved(app, CLOCK, Some(&rang.plugin));
        let ticket = rang.ticket.clone();
        if ToWindow::PluginRang(rang).to(app, TO).is_err() {
            with(app, |kept| kept.ended(&ticket, false, now.0));
        }
    }
}

#[tauri::command(async)]
pub fn plugin_rang(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    ticket: String,
    heard: bool,
) -> Answer<()> {
    crate::plugins::kept::from_window::only(&window, TO)?;
    let owner = with(&app, |kept| {
        let owner = kept
            .waiting
            .get(&ticket)
            .map(|(wake, _)| wake.owner.clone());
        kept.ended(&ticket, heard, Timestamp::now());
        owner
    });
    // One that came once and was heard is there no more.
    if let Some(owner) = owner {
        watches::moved(&app, CLOCK, Some(&owner));
    }
    Ok(())
}

fn shown(book: &Book, id: &str) -> Listing {
    let all = book.standing(id, Timestamp::now(), &TimeZone::system());
    Listing {
        alarms: all.into_iter().map(Shown::from).collect(),
        lost: book.lost(id),
    }
}

#[tauri::command(async)]
pub fn plugin_alarms(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    id: String,
) -> Answer<Listing> {
    setup::main_or_its_own(&window, &id)?;
    Ok(with(&app, |kept| shown(&kept.book, &id)))
}

#[tauri::command(async)]
pub fn plugin_alarm_turn(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    id: String,
    alarm: String,
    off: bool,
) -> Answer<Listing> {
    setup::main_or_its_own(&window, &id)?;
    let listing = with(&app, |kept| {
        let (now, here) = (Timestamp::now(), TimeZone::system());
        kept.book
            .turn(&id, &alarm, off, now, &here)
            .map_err(|_| Refusal::of("unwritable"))?;
        Answer::Ok(shown(&kept.book, &id))
    })?;
    watches::moved(&app, CLOCK, Some(&id));
    Ok(listing)
}

#[cfg(test)]
#[path = "alarms_test.rs"]
mod tests;
