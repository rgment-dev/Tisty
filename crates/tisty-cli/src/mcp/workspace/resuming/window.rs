use tisty_core::event::Event;

use super::seen_mark::Seen;

pub(in crate::mcp) enum Since {
    At(jiff::Timestamp),
    Seen(Seen),
    Asked(Window),
}

/// What `since` asked for: after `from`, up to `to` when it has one, the first `skip` already heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::mcp) struct Window {
    pub(in crate::mcp) from: jiff::Timestamp,
    pub(in crate::mcp) to: Option<jiff::Timestamp>,
    pub(in crate::mcp) skip: usize,
    pub(in crate::mcp) day: Option<jiff::civil::Date>,
}

impl Window {
    /// A `cursor`, an instant with its offset, or a local day such as 2026-12-10.
    pub(in crate::mcp) fn read(said: &str, zone: &jiff::tz::TimeZone) -> Option<Window> {
        let said = said.trim();
        if let Some((from, rest)) = said.split_once('/') {
            let (to, skip) = rest.rsplit_once('+')?;
            return Some(Window {
                from: from.parse().ok()?,
                to: Some(to.parse().ok()?),
                skip: skip.parse().ok()?,
                day: None,
            });
        }
        if let Ok(from) = said.parse::<jiff::Timestamp>() {
            return Some(Window {
                from,
                to: None,
                skip: 0,
                day: None,
            });
        }
        let day = said.parse::<jiff::civil::Date>().ok()?;
        // The start of the day, not its midnight: a day the clocks skip midnight starts at one.
        let start = |on: jiff::civil::Date| {
            on.to_zoned_datetime(zone.clone())
                .ok()
                .map(|at| at.timestamp())
        };
        let before = |at: jiff::Timestamp| at.checked_sub(jiff::SignedDuration::from_nanos(1)).ok();
        Some(Window {
            from: before(start(day)?)?,
            to: Some(before(start(day.tomorrow().ok()?)?)?),
            skip: 0,
            day: Some(day),
        })
    }

    /// Where the page after this one starts, with the window held where it was.
    pub(in crate::mcp) fn next(&self, head: jiff::Timestamp, shown: usize) -> String {
        let to = self.to.unwrap_or(head);
        format!("{}/{}+{}", self.from, to, self.skip + shown)
    }
}

impl Since {
    pub(super) fn passed(&self, event: &Event) -> bool {
        match self {
            Since::At(at) => event.timestamp > *at,
            Since::Seen(seen) => seen
                .get(&event.device.0)
                .is_none_or(|was| (event.timestamp, event.seq) > *was),
            Since::Asked(window) => {
                event.timestamp > window.from && window.to.is_none_or(|to| event.timestamp <= to)
            }
        }
    }

    pub(in crate::mcp) fn latest(&self) -> Option<jiff::Timestamp> {
        match self {
            Since::At(at) => Some(*at),
            Since::Seen(seen) => seen.values().map(|(at, _)| *at).max(),
            Since::Asked(window) => Some(window.from),
        }
    }
}
