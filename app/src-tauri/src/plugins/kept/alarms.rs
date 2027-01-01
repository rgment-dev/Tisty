//! The alarms the plugins asked for: kept in the book, and those that came and wait for an answer.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use tauri::Manager;
use tisty_session::alarms::{Book, Wake};

use crate::to_window::Rang;
use crate::{Session, held};

// Well past what a page has to open and answer, as hidden in the tray the window's timers run a minute apart.
const WITHIN: Duration = Duration::from_mins(5);

pub(crate) struct Kept {
    pub(crate) book: Book,
    pub(crate) waiting: HashMap<String, (Wake, Instant)>,
}

impl Kept {
    pub(crate) fn comes(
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

    pub(crate) fn ended(&mut self, ticket: &str, heard: bool, now: Timestamp) {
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

pub(crate) fn with<T>(app: &tauri::AppHandle, work: impl FnOnce(&mut Kept) -> T) -> T {
    let folder = || {
        let session = app.state::<Mutex<Session>>();
        held(&session).paths.plugin_alarms()
    };
    app.state::<Clock>().with(folder, work)
}

/// A plugin that goes takes its alarms with it: another given the same id later finds none.
pub fn forget(app: &tauri::AppHandle, id: &str) -> std::io::Result<()> {
    with(app, |kept| {
        kept.waiting.retain(|_, (wake, _)| wake.owner != id);
        kept.book.forget(id)
    })
}

pub(crate) fn told(at: DateTime) -> String {
    at.strftime("%Y-%m-%dT%H:%M").to_string()
}
