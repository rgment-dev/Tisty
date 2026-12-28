use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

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

/// A copy of a segment under another name, such as `active (1).tisty`: no history has it, so it tells nothing of one.
pub(super) fn stray_copy(name: &str) -> bool {
    written_in(name).is_some_and(|(_, leaf)| leaf.ends_with(".tisty")) && segment_of(name).is_none()
}

/// A place seen once: what it listed, and where to read the few files a size does not tell enough of.
pub(super) struct Side<'a> {
    pub listed: &'a [Seen],
    pub from: From<'a>,
}

#[derive(Clone, Copy)]
pub(super) enum From<'a> {
    Cloud(&'a dyn Remote),
    Here(&'a Path),
}

impl From<'_> {
    fn read(self, name: &str) -> Result<Vec<u8>, Hitch> {
        let mut said = Vec::new();
        match self {
            Self::Cloud(remote) => {
                remote.fetch(name, 0, &mut said)?;
            }
            Self::Here(data) => {
                said = std::fs::read(data.join(name)).map_err(|e| Hitch::Broke(e.to_string()))?;
            }
        }
        Ok(said)
    }
}

/// The computers whose history in `behind` is not known to stand whole in `kept`. A history only grows, so names, sizes
/// and the number each live segment gives itself tell; whatever leaves a doubt counts as not whole. A closed segment
/// missing in `behind` leaves none: it went already, and there is nothing of it to lose.
pub(super) fn not_held(behind: &Side, kept: &Side) -> Result<BTreeSet<String>, Hitch> {
    let ours = histories_in(kept.listed);
    let mut late = BTreeSet::new();
    for (device, history) in histories_in(behind.listed) {
        let held = match ours.get(device).filter(|ours| ours.has_closed(&history)) {
            None => false,
            Some(ours) => match history.live {
                None => true,
                Some(bytes) => ours.has_live(device, (&history, bytes), behind, kept)?,
            },
        };
        if !held {
            late.insert(device.to_string());
        }
    }
    Ok(late)
}

struct Live {
    number: Option<u64>,
    bytes: u64,
}

// Read rather than deduced from the closed ones: the two do not go up at once, so the live one may be older or newer.
fn live_in(from: From, device: &str) -> Result<Option<Live>, Hitch> {
    let named = format!("{}/{device}/active.tisty", tisty_sync::STORE);
    let said = match from.read(&named) {
        Ok(said) => said,
        // One that does not open tells nothing of its own computer, and stops nothing of the others.
        Err(Hitch::Missing(_) | Hitch::Broke(_)) => return Ok(None),
        Err(other) => return Err(other),
    };
    let number =
        said.split(|one| *one == b'\n')
            .rev()
            .find_map(|line| match tisty_core::seal::read(line) {
                tisty_core::seal::Line::Seal(read) => Some(u64::from(read.seal.seg)),
                _ => None,
            });
    let bytes = said.len() as u64;
    Ok(Some(Live { number, bytes }))
}

pub(super) fn written_in(name: &str) -> Option<(&str, &str)> {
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
            None => false,
        };
        history.unclear |= twice;
    }
    found
}

impl History {
    fn has_closed(&self, behind: &Self) -> bool {
        let whole = self.closed.keys().copied().eq(1..=self.closed.len() as u64);
        let same = |(number, bytes): (&u64, &u64)| self.closed.get(number) == Some(bytes);
        whole && !self.unclear && !behind.unclear && behind.closed.iter().all(same)
    }

    fn has_live(
        &self,
        device: &str,
        (history, bytes): (&Self, u64),
        behind: &Side,
        kept: &Side,
    ) -> Result<bool, Hitch> {
        // Only a history that never closed one can go without a number, as it has a single segment.
        let only = (history.closed.is_empty() && self.closed.is_empty()).then_some(1);
        let numbered = |side: &Side| -> Result<Option<(u64, u64)>, Hitch> {
            Ok(live_in(side.from, device)?
                .and_then(|live| Some((live.number.or(only)?, live.bytes))))
        };
        let Some((number, _)) = numbered(behind)? else {
            return Ok(false);
        };
        if let Some(closed) = self.closed.get(&number) {
            return Ok(*closed >= bytes);
        }
        if self.closed.len() as u64 + 1 != number || self.live.is_none() {
            return Ok(false);
        }
        Ok(numbered(kept)?.is_some_and(|(ours, held)| ours == number && held >= bytes))
    }
}

#[cfg(test)]
#[path = "histories_test.rs"]
mod tests;
