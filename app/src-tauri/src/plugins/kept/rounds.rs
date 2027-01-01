use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use tisty_plugin::calls::{ROUNDS_A_DAY, ROUNDS_APART_MS};

const EVERY: Duration = Duration::from_millis(ROUNDS_APART_MS);

#[derive(Default)]
struct Spent {
    last: Option<Instant>,
    day: u64,
    rounds: u32,
}

#[derive(Default)]
pub struct Rounds(Mutex<HashMap<String, Spent>>);

impl Rounds {
    pub(crate) fn take(&self, id: &str, now: Instant, day: u64) -> Result<(), &'static str> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let spent = all.entry(id.to_owned()).or_default();
        if spent
            .last
            .is_some_and(|last| now.saturating_duration_since(last) < EVERY)
        {
            return Err("busy");
        }
        if spent.day != day {
            (spent.day, spent.rounds) = (day, 0);
        }
        if spent.rounds >= ROUNDS_A_DAY {
            return Err("full");
        }
        spent.last = Some(now);
        spent.rounds += 1;
        Ok(())
    }

    pub(crate) fn give_back(&self, id: &str, day: u64) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(spent) = all.get_mut(id).filter(|spent| spent.day == day) {
            spent.rounds = spent.rounds.saturating_sub(1);
        }
    }
}

#[cfg(test)]
#[path = "rounds_test.rs"]
mod tests;
