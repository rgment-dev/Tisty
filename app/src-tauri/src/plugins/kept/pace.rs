//! How fast a plugin may write in the tasks.

use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use tisty_plugin::calls::items::{A_WHILE_MS, MOST_AT_A_TIME};
use tisty_plugin::record::Installed;

use crate::plugin_bridge::Refused;

/// A board sorted at once may move this many: past them each waits its turn, and none is refused.
#[cfg(tisty_flag = "plugin_api_next")]
pub const MOST_CHANGED: usize = 100;
pub const A_WHILE: Duration = Duration::from_millis(A_WHILE_MS);

/// When each plugin asked to write in the tasks, so none fills them faster than a person reads.
#[derive(Debug, Default)]
pub struct Pace(pub(crate) BTreeMap<String, VecDeque<Instant>>);

impl Pace {
    pub(crate) fn asked(&mut self, record: &Installed, now: Instant) -> Result<(), Refused> {
        let begun = self.0.entry(record.id.clone()).or_default();
        begun.retain(|at| now.saturating_duration_since(*at) < A_WHILE);
        if begun.len() >= MOST_AT_A_TIME {
            return Err(Refused::Busy);
        }
        begun.push_back(now);
        Ok(())
    }

    /// How long to wait for its turn to change one more, or none and the turn is taken.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub(crate) fn turn(&mut self, plugin: &str) -> Option<Duration> {
        const LOOKS_AGAIN: Duration = Duration::from_millis(100);
        let now = Instant::now();
        let begun = self.0.entry(plugin.to_owned()).or_default();
        begun.retain(|at| now.saturating_duration_since(*at) < A_WHILE);
        if begun.len() >= MOST_CHANGED {
            return Some(LOOKS_AGAIN);
        }
        begun.push_back(now);
        None
    }

    pub(crate) fn give_back(&mut self, record: &Installed, at: Instant) {
        let begun = self.0.get_mut(&record.id);
        if let Some((begun, turn)) = begun.and_then(|all| {
            all.iter()
                .rposition(|one| *one == at)
                .map(|turn| (all, turn))
        }) {
            begun.remove(turn);
        }
    }
}
