use std::collections::{BTreeMap, BTreeSet};

use crate::Seen;

#[derive(Default)]
struct History {
    closed: BTreeMap<u64, u64>,
    live: Option<u64>,
    unclear: bool,
}

/// The computer that wrote a segment, and its number: none for the live one, which takes the next as it closes.
pub(super) fn segment_of(name: &str) -> Option<(&str, Option<u64>)> {
    let (device, leaf) = written_in(name)?;
    tisty_core::store::is_segment(leaf).then(|| (device, stem_of(leaf).parse().ok()))
}

/// The computers whose history in `behind` is not known to stand whole in `kept`. A history only grows, so names and
/// sizes tell; whatever leaves a doubt counts as not whole.
pub(super) fn not_held(behind: &[Seen], kept: &[Seen]) -> BTreeSet<String> {
    let kept = histories_in(kept);
    histories_in(behind)
        .into_iter()
        .filter(|(device, history)| !kept.get(device).is_some_and(|kept| kept.holds(history)))
        .map(|(device, _)| device.to_string())
        .collect()
}

fn written_in(name: &str) -> Option<(&str, &str)> {
    let within = name.strip_prefix(tisty_sync::STORE)?.strip_prefix('/')?;
    within.split_once('/')
}

fn stem_of(leaf: &str) -> &str {
    leaf.strip_suffix(".tisty").unwrap_or(leaf)
}

fn histories_in(all: &[Seen]) -> BTreeMap<&str, History> {
    let mut found: BTreeMap<&str, History> = BTreeMap::new();
    for one in all {
        let Some((device, _)) = written_in(&one.name).filter(|(_, leaf)| leaf.ends_with(".tisty"))
        else {
            continue;
        };
        let history = found.entry(device).or_default();
        let twice = match segment_of(&one.name) {
            Some((_, Some(number))) => history.closed.insert(number, one.bytes).is_some(),
            Some((_, None)) => history.live.replace(one.bytes).is_some(),
            None => true,
        };
        history.unclear |= twice;
    }
    found
}

impl History {
    fn numbered(&self) -> bool {
        !self.unclear && self.closed.keys().copied().eq(1..=self.closed.len() as u64)
    }

    fn holds(&self, behind: &Self) -> bool {
        self.numbered()
            && behind.numbered()
            && behind
                .closed
                .iter()
                .all(|(number, bytes)| self.closed.get(number) == Some(bytes))
            && behind.live.is_none_or(|live| self.reaches(behind, live))
    }

    // Closed over here since, the live segment over there answers to its number; still open, both have to be the same one.
    fn reaches(&self, behind: &Self, live: u64) -> bool {
        let next = behind.closed.len() as u64 + 1;
        match self.closed.get(&next) {
            Some(closed) => *closed >= live,
            None => {
                self.closed.len() == behind.closed.len()
                    && self.live.is_some_and(|ours| ours >= live)
            }
        }
    }
}

#[cfg(test)]
#[path = "histories_test.rs"]
mod tests;
