use std::time::{Instant, SystemTime, UNIX_EPOCH};

use tisty_plugin::bridge::holds;

use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::rounds::Rounds;

pub const PERMISSION: &str = "sync.run";
const DAY: u64 = 24 * 60 * 60;

fn today() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() / DAY)
}

fn may(approved: &Approved, id: &str) -> Result<(), &'static str> {
    match approved.record(id) {
        Some(record) if holds(&record, PERMISSION) => Ok(()),
        _ => Err("stopped"),
    }
}

#[tauri::command]
pub fn plugin_round(
    id: String,
    approved: tauri::State<'_, Approved>,
    rounds: tauri::State<'_, Rounds>,
) -> Result<(), &'static str> {
    may(&approved, &id)?;
    rounds.take(&id, Instant::now(), today())
}

#[tauri::command]
pub fn plugin_round_held(id: String, rounds: tauri::State<'_, Rounds>) {
    rounds.give_back(&id, today());
}

#[cfg(test)]
#[path = "rounds_test.rs"]
mod tests;
