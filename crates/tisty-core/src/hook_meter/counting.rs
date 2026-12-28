use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::{DAYS, RECENT_DAYS, of_version};
use crate::hook_runs::{self, Call};

const MARKS: &str = "marks.json";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Period {
    Change,
    Week,
    #[default]
    Month,
}

/// From when the person counts each hook, by its name; nothing before its mark counts in any period.
pub type Marks = BTreeMap<String, jiff::Timestamp>;

#[derive(Debug, Clone, Default)]
pub struct Counting {
    pub period: Period,
    pub marks: Marks,
}

impl Counting {
    pub(super) fn marked<'a>(&self, hook: &str, runs: &[Call<'a>]) -> Vec<Call<'a>> {
        match self.marks.get(hook) {
            Some(mark) => from(runs, *mark),
            None => runs.to_vec(),
        }
    }

    /// From when a hook with no call counted is counted.
    pub(super) fn starts(
        &self,
        hook: &str,
        latest: jiff::Timestamp,
        now: jiff::Timestamp,
    ) -> jiff::Timestamp {
        let mark = self.marks.get(hook).copied();
        let period = match self.period {
            // Registered since the last call, and nothing here says when.
            Period::Change => Some(latest),
            Period::Week => days_before(now, RECENT_DAYS),
            Period::Month => days_before(now, DAYS),
        };
        period.max(mark).unwrap_or(latest)
    }

    pub(super) fn within<'a>(
        &self,
        runs: &[Call<'a>],
        running: Option<&str>,
        now: jiff::Timestamp,
    ) -> Vec<Call<'a>> {
        match self.period {
            Period::Change => since_change(runs, running),
            Period::Week => days_before(now, RECENT_DAYS)
                .map(|since| from(runs, since))
                .unwrap_or_default(),
            Period::Month => runs.to_vec(),
        }
    }
}

pub(super) fn days_before(now: jiff::Timestamp, days: i64) -> Option<jiff::Timestamp> {
    now.checked_sub(jiff::SignedDuration::from_hours(24 * days))
        .ok()
}

fn from<'a>(runs: &[Call<'a>], since: jiff::Timestamp) -> Vec<Call<'a>> {
    runs.iter()
        .copied()
        .filter(|run| run.at() >= since)
        .collect()
}

// A version that comes back counts from its return. Each distribution registers on its own, so one that still runs an
// earlier version says nothing of when the others changed.
fn since_change<'a>(runs: &[Call<'a>], running: Option<&str>) -> Vec<Call<'a>> {
    let mut another: BTreeMap<Option<u32>, jiff::Timestamp> = BTreeMap::new();
    if running.is_some() {
        for run in runs.iter().filter(|run| run.version().is_some()) {
            if run.version() != running {
                another.insert(run.distro_key(), run.at());
            }
        }
    }
    of_version(runs, running)
        .into_iter()
        .filter(|run| {
            another
                .get(&run.distro_key())
                .is_none_or(|last| run.at() > *last)
        })
        .collect()
}

fn marks_file(cache: &Path) -> PathBuf {
    hook_runs::folder(cache).join(MARKS)
}

// One from before the oldest call kept hides nothing, and one ahead of the clock would hide them all.
fn standing(mark: jiff::Timestamp, now: jiff::Timestamp) -> bool {
    mark <= now && days_before(now, DAYS).is_some_and(|oldest| mark >= oldest)
}

pub fn marks(cache: &Path, now: jiff::Timestamp) -> Marks {
    let Ok(said) = std::fs::read(marks_file(cache)) else {
        return Marks::new();
    };
    let mut marks: Marks = serde_json::from_slice(&said).unwrap_or_default();
    marks.retain(|_, mark| standing(*mark, now));
    marks
}

/// Counts a hook from now on, or all its calls again. No call kept is touched.
pub fn mark(cache: &Path, hook: &str, on: bool, now: jiff::Timestamp) -> crate::Result<()> {
    let mut all = marks(cache, now);
    match on {
        true => all.insert(hook.to_string(), now),
        false => all.remove(hook),
    };
    std::fs::create_dir_all(hook_runs::folder(cache))?;
    crate::store::write_atomic(&marks_file(cache), &serde_json::to_vec(&all)?)
}

#[cfg(test)]
#[path = "counting_test.rs"]
mod tests;
