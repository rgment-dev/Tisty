//! When a plugin asked to be woken: what it asks is kept in the book, and each time that comes is told to its page.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use serde::Serialize;
use serde_json::Value;
use tauri::Manager;
use tisty_core::text::{one_line, plainly};
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::clock::{
    ClockAlarm, ClockEvery, ClockList, ClockSet, ClockUnit, ClockWhen, OWN,
};
use tisty_plugin::calls::things::{Opened, Outcome};
use tisty_plugin::calls::{Call, Change, Count, Day, Fault, Listed, Refused, json, read};
use tisty_plugin::manifest::hidden_or_reordering;
use tisty_plugin::watching::CLOCK;
use tisty_session::alarms::{self, Book, Every, Standing, Unit, Wake};

use super::{Called, live};
use crate::plugins::kept::approved::Approved;
use crate::to_window::{Rang, ToWindow};
use crate::viewing::plugin_setup;
use crate::{Answer, Refusal, Session, held};

const TO: &str = "main";
// Well past what a page has to open and answer, as hidden in the tray the window's timers run a minute apart.
const WITHIN: Duration = Duration::from_mins(5);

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

struct Kept {
    book: Book,
    waiting: HashMap<String, (Wake, Instant)>,
}

impl Kept {
    fn comes(
        &mut self,
        (now, here): (Timestamp, &TimeZone),
        since: Instant,
        may: impl Fn(&str) -> bool,
    ) -> Vec<Rang> {
        let silent = self
            .waiting
            .extract_if(|_, (_, at)| since.saturating_duration_since(*at) > WITHIN);
        for (_, (wake, _)) in silent.collect::<Vec<_>>() {
            self.book.unheard(&wake, now);
        }
        let wakes = self.book.wakes(now, here, may);
        wakes
            .into_iter()
            .map(|wake| {
                let ticket = ulid::Ulid::generate().to_string();
                let rang = Rang {
                    ticket: ticket.clone(),
                    plugin: wake.owner.clone(),
                    alarm: wake.ring.alarm.clone(),
                    at: told(wake.ring.at),
                    late: wake.ring.late,
                };
                self.waiting.insert(ticket, (wake, since));
                rang
            })
            .collect()
    }

    fn ended(&mut self, ticket: &str, heard: bool, now: Timestamp) {
        let Some((wake, _)) = self.waiting.remove(ticket) else {
            return;
        };
        match heard {
            // Not written, it is still taken as told while Tisty runs.
            true => drop(self.book.answered(&wake)),
            false => self.book.unheard(&wake, now),
        }
    }
}

/// Read from the disk the first time anybody looks.
#[derive(Default)]
pub struct Clock(Mutex<Option<Kept>>);

impl Clock {
    fn with<T>(
        &self,
        folder: impl FnOnce() -> std::path::PathBuf,
        work: impl FnOnce(&mut Kept) -> T,
    ) -> T {
        let mut kept: MutexGuard<'_, Option<Kept>> =
            self.0.lock().unwrap_or_else(PoisonError::into_inner);
        work(kept.get_or_insert_with(|| Kept {
            book: Book::open(folder()),
            waiting: HashMap::new(),
        }))
    }
}

fn with<T>(app: &tauri::AppHandle, work: impl FnOnce(&mut Kept) -> T) -> T {
    let folder = || {
        let session = app.state::<Mutex<Session>>();
        held(&session).paths.plugin_alarms()
    };
    app.state::<Clock>().with(folder, work)
}

fn told(at: DateTime) -> String {
    at.strftime("%Y-%m-%dT%H:%M").to_string()
}

fn when(asked: &ClockWhen) -> Result<(DateTime, Option<Every>), Refused> {
    let at = match asked.at {
        Day::Whole(day) => day.to_datetime(jiff::civil::Time::midnight()),
        Day::At(at) => at,
    };
    let every = asked
        .every
        .0
        .as_ref()
        .map(|every| {
            let unit = match every.unit {
                ClockUnit::Minute => Unit::Minute,
                ClockUnit::Hour => Unit::Hour,
                ClockUnit::Day => Unit::Day,
                ClockUnit::Week => Unit::Week,
                ClockUnit::Month => Unit::Month,
            };
            let count = u16::try_from(every.count.0).map_err(|_| Refused::Invalid)?;
            Ok::<_, Refused>(Every { count, unit })
        })
        .transpose()?;
    Ok((at, every))
}

fn refused(why: alarms::Refused) -> Refused {
    match why {
        alarms::Refused::Past => Refused::Invalid,
        alarms::Refused::TooOften => Refused::Unfit,
        alarms::Refused::Full => Refused::Full,
        alarms::Refused::Failed => Refused::Failed,
    }
}

fn set(
    book: &mut Book,
    plugin: &str,
    asked: &ClockSet,
    (now, here): (Timestamp, &TimeZone),
) -> Result<Outcome, Refused> {
    let name = asked.alarm.as_str();
    let said = match &asked.when {
        Change::Set(one) => book.set(plugin, name, when(one)?, now, here),
        Change::Clear => book.stop(plugin, name).map(|()| alarms::Set::Done),
        Change::Keep => return Err(Refused::Invalid),
    };
    said.map_err(refused).map(|said| match said {
        alarms::Set::Done => Outcome::Done,
        alarms::Set::Declined => Outcome::Declined,
    })
}

fn listed(book: &Book, plugin: &str, (now, here): (Timestamp, &TimeZone)) -> Listed<ClockAlarm> {
    let every = |one: Every| ClockEvery {
        count: Count(one.count.into()),
        unit: match one.unit {
            Unit::Minute => ClockUnit::Minute,
            Unit::Hour => ClockUnit::Hour,
            Unit::Day => ClockUnit::Day,
            Unit::Week => ClockUnit::Week,
            Unit::Month => ClockUnit::Month,
        },
    };
    let all = book.standing(plugin, now, here).into_iter();
    Listed::whole(
        all.map(|one| ClockAlarm {
            alarm: one.alarm,
            every: one.every.map(every),
            next: one.next.filter(|_| !one.off).map(told),
            off: one.off,
        })
        .collect(),
    )
}

pub fn answer(called: &Called<'_>) -> Result<Value, Fault> {
    match called.door.name {
        ClockSet::NAME => sets(called),
        ClockList::NAME => {
            read::<ClockList>(called.args)?;
            let now = (Timestamp::now(), &TimeZone::system());
            let own = with(called.app, |kept| listed(&kept.book, called.pass.id(), now));
            Ok(json(&own)?)
        }
        _ => Err(Refused::Unknown.into()),
    }
}

fn sets(called: &Called<'_>) -> Result<Value, Fault> {
    let call = read::<ClockSet>(called.args)?;
    let now = (Timestamp::now(), &TimeZone::system());
    let answer = with(called.app, |kept| {
        // Looked at with the book in hand: one that was just removed never leaves an alarm behind.
        if (called.stopped)() {
            return Err(Refused::Cancelled);
        }
        set(&mut kept.book, called.pass.id(), &call, now)
    })?;
    Ok(json(&Opened { answer })?)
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
        live::moved(app, CLOCK, Some(&rang.plugin));
        let ticket = rang.ticket.clone();
        if ToWindow::PluginRang(rang).to(app, TO).is_err() {
            with(app, |kept| kept.ended(&ticket, false, now.0));
        }
    }
}

/// A plugin that goes takes its alarms with it: another given the same id later finds none.
pub fn forget(app: &tauri::AppHandle, id: &str) -> std::io::Result<()> {
    with(app, |kept| {
        kept.waiting.retain(|_, (wake, _)| wake.owner != id);
        kept.book.forget(id)
    })
}

#[tauri::command(async)]
pub fn plugin_rang(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    ticket: String,
    heard: bool,
) -> Answer<()> {
    crate::plugins::running::capture::only(&window, TO)?;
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
        live::moved(&app, CLOCK, Some(&owner));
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
    plugin_setup::main_or_its_own(&window, &id)?;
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
    plugin_setup::main_or_its_own(&window, &id)?;
    let listing = with(&app, |kept| {
        let (now, here) = (Timestamp::now(), TimeZone::system());
        kept.book
            .turn(&id, &alarm, off, now, &here)
            .map_err(|_| Refusal::of("unwritable"))?;
        Answer::Ok(shown(&kept.book, &id))
    })?;
    live::moved(&app, CLOCK, Some(&id));
    Ok(listing)
}

#[cfg(test)]
#[path = "clock_test.rs"]
mod tests;
