use std::collections::{BTreeMap, BTreeSet};

use crate::{Hitch, Remote, Seen};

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
pub(super) fn not_held(
    behind: &[Seen],
    kept: &[Seen],
    from: &dyn Remote,
) -> Result<BTreeSet<String>, Hitch> {
    let kept = histories_in(kept);
    let mut late = BTreeSet::new();
    for (device, history) in histories_in(behind) {
        let held = match kept.get(device) {
            Some(kept) if kept.closed.is_empty() || !history.closed.is_empty() => {
                kept.holds(&history, history.closed.len() as u64 + 1)
            }
            // The closed ones may have gone in a wipe before this, so only the live one itself tells its number.
            Some(kept) => match history.live {
                Some(_) => {
                    numbered_in(from, device)?.is_some_and(|live| kept.holds(&history, live))
                }
                None => kept.holds(&history, 1),
            },
            None => false,
        };
        if !held {
            late.insert(device.to_string());
        }
    }
    Ok(late)
}

fn numbered_in(from: &dyn Remote, device: &str) -> Result<Option<u64>, Hitch> {
    let mut said = Vec::new();
    match from.fetch(
        &format!("{}/{device}/active.tisty", tisty_sync::STORE),
        0,
        &mut said,
    ) {
        Ok(_) => {}
        Err(Hitch::Missing(_)) => return Ok(None),
        Err(other) => return Err(other),
    }
    Ok(said
        .split(|one| *one == b'\n')
        .rev()
        .find_map(|line| match tisty_core::seal::read(line) {
            tisty_core::seal::Line::Seal(read) => Some(u64::from(read.seal.seg)),
            _ => None,
        }))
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

    fn holds(&self, behind: &Self, live_as: u64) -> bool {
        self.numbered()
            && behind.numbered()
            && behind
                .closed
                .iter()
                .all(|(number, bytes)| self.closed.get(number) == Some(bytes))
            && behind.live.is_none_or(|live| self.reaches(live_as, live))
    }

    // Closed over here since, the live segment over there answers to its number; still open, both have to be the same one.
    fn reaches(&self, number: u64, live: u64) -> bool {
        match self.closed.get(&number) {
            Some(closed) => *closed >= live,
            None => {
                self.closed.len() as u64 + 1 == number && self.live.is_some_and(|ours| ours >= live)
            }
        }
    }
}

#[cfg(test)]
#[path = "histories_test.rs"]
mod tests;
