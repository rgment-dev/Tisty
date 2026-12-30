//! What a calendar holds, day by day: one that repeats is told once for each day it falls on.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Span, ZonedDateTime};

use super::read::{Calendar, Item, Kind, Stamp};
use super::taking::fingerprint;
use super::turns::{Rule, around};
use super::when::{civil, own_zone, when};

const DAYS_AT_MOST: usize = 20_000;
/// A long note goes with each day of its repeat.
const BYTES_AT_MOST: usize = 16 * 1024 * 1024;
/// How many weeks, months or the like all its repeats are followed through.
const LOOKS_AT_MOST: u32 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Day {
    /// The same each time the calendar is read.
    pub id: String,
    pub title: String,
    /// As 2026-12-21 for a whole day, or 2026-12-21T09:30 on this clock.
    pub starts: String,
    /// The last day it takes, or the hour it ends.
    pub ends: Option<String>,
    pub place: String,
    pub text: String,
}

fn said(at: DateTime, timed: bool) -> String {
    let form = if timed { "%Y-%m-%dT%H:%M" } else { "%Y-%m-%d" };
    at.strftime(form).to_string()
}

fn named(item: &Item) -> String {
    item.uid.clone().unwrap_or_else(|| fingerprint(item))
}

/// The clock of who wrote an event. Its days are counted on it, and only then read on this one.
struct Clock<'a> {
    zone: Option<TimeZone>,
    timed: bool,
    here: &'a TimeZone,
}

impl Clock<'_> {
    /// When that is on its clock, and whether it says a day alone.
    fn own(&self, stamp: &Stamp) -> Option<(DateTime, bool)> {
        let at = civil(&stamp.value)?;
        let zones = (own_zone(stamp), &self.zone);
        let at = match zones {
            (Some(its), Some(own)) if !stamp.date_only => {
                let there = at.to_zoned_datetime(its).ok()?;
                there.with_time_zone(own.clone()).datetime()
            }
            _ => at,
        };
        Some((at, stamp.date_only || !self.timed))
    }

    fn here(&self, at: DateTime, long: Option<SignedDuration>) -> Option<(DateTime, DateTime)> {
        let long = long.unwrap_or_default();
        let Some(zone) = self.zone.as_ref().filter(|_| self.timed) else {
            return Some((at, at.checked_add(long).ok()?));
        };
        let start = at.to_zoned_datetime(zone.clone()).ok()?;
        let end = start.checked_add(long).ok()?;
        let here = |one: ZonedDateTime| one.with_time_zone(self.here.clone()).datetime();
        Some((here(start), here(end)))
    }

    fn long(&self, item: &Item, own: DateTime) -> Option<SignedDuration> {
        let Some(end) = &item.end else {
            return item.duration.map(SignedDuration::from_secs);
        };
        let (end, _) = self.own(end)?;
        let Some(zone) = self.zone.as_ref().filter(|_| self.timed) else {
            return Some(end.duration_since(own));
        };
        let at = |one: DateTime| Some(one.to_zoned_datetime(zone.clone()).ok()?.timestamp());
        Some(at(end)?.duration_since(at(own)?))
    }
}

/// None when it holds more than anybody could look at. A repeat that is not followed is told on its first day alone.
pub fn days(calendar: &Calendar, now: &ZonedDateTime) -> Option<Vec<Day>> {
    let here = now.time_zone();
    let (first, last) = around(now.date());
    // A day more, since this clock may be ahead or behind.
    let wide = (
        first.yesterday().unwrap_or(first),
        last.tomorrow().unwrap_or(last),
    );
    let mut out: Vec<(DateTime, Day)> = Vec::new();
    let mut bytes = 0;
    let mut looks = LOOKS_AT_MOST;
    let events = || calendar.items.iter().filter(|one| one.kind == Kind::Event);
    let mut changed: BTreeMap<String, BTreeSet<DateTime>> = BTreeMap::new();
    for item in events() {
        if let Some(at) = item.replaces.as_ref().and_then(|one| when(one, here)) {
            changed.entry(named(item)).or_default().insert(at.spec.at);
        }
    }
    for item in events() {
        let Some((stamp, own)) = item
            .start
            .as_ref()
            .and_then(|one| Some((one, civil(&one.value)?)))
        else {
            continue;
        };
        let clock = Clock {
            zone: own_zone(stamp),
            timed: !stamp.date_only,
            here,
        };
        let long = clock.long(item, own).filter(|long| !long.is_negative());
        let id = named(item);
        let mut add = |id: String, (at, end): (DateTime, DateTime)| {
            bytes += id.len() + item.summary.len() + item.location.len() + item.description.len();
            let end = match clock.timed {
                true => Some(end),
                // A whole day ends as the next one begins.
                false => end.checked_sub(Span::new().days(1)).ok(),
            };
            let end = end.filter(|_| long.is_some()).map(|end| end.max(at));
            let day = Day {
                id,
                title: item.summary.clone(),
                starts: said(at, clock.timed),
                ends: end.map(|one| said(one, clock.timed)),
                place: item.location.clone(),
                text: item.description.clone(),
            };
            out.push((at, day));
            out.len() <= DAYS_AT_MOST && bytes <= BYTES_AT_MOST
        };
        if item.cancelled {
            continue;
        }
        let Some(start) = clock.here(own, long) else {
            continue;
        };
        if let Some(moved) = &item.replaces {
            let from = when(moved, here).map_or(start.0, |one| one.spec.at);
            if !add(at_turn(&id, from, clock.timed), start) {
                return None;
            }
            continue;
        }
        let rule = item.rule.as_deref().and_then(|one| Rule::read(one, own));
        if rule.is_none() && item.also.is_empty() {
            if !add(id, start) {
                return None;
            }
            continue;
        }
        let turns = match &rule {
            Some(rule) => rule.turns(own, wide, &mut looks)?,
            None => vec![own],
        };
        let until = rule
            .as_ref()
            .and_then(|rule| rule.until.as_deref())
            .and_then(|one| clock.own(&until_stamp(one, stamp)));
        let out_of_it: Vec<(DateTime, bool)> = item
            .without
            .iter()
            .filter_map(|one| clock.own(one))
            .collect();
        let whole: BTreeSet<_> = out_of_it
            .iter()
            .filter(|one| one.1)
            .map(|one| one.0.date())
            .collect();
        let exact: BTreeSet<_> = out_of_it
            .iter()
            .filter(|one| !one.1)
            .map(|one| one.0)
            .collect();
        let also = item.also.iter().filter_map(|one| Some(clock.own(one)?.0));
        let all: BTreeSet<DateTime> = turns
            .into_iter()
            .filter(|at| match until {
                Some((until, true)) => at.date() <= until.date(),
                Some((until, false)) => *at <= until,
                None => true,
            })
            .chain(also)
            .filter(|at| !whole.contains(&at.date()) && !exact.contains(at))
            .collect();
        let changed = changed.get(&id);
        for at in all {
            let Some(turn) = clock.here(at, long) else {
                continue;
            };
            let moved = changed.is_some_and(|all| all.contains(&turn.0));
            if moved || !(first..=last).contains(&turn.0.date()) {
                continue;
            }
            if !add(at_turn(&id, turn.0, clock.timed), turn) {
                return None;
            }
        }
    }
    out.sort_by(|one, two| (one.0, &one.1.id).cmp(&(two.0, &two.1.id)));
    Some(out.into_iter().map(|(_, day)| day).collect())
}

fn at_turn(id: &str, at: DateTime, timed: bool) -> String {
    format!("{id}@{}", said(at, timed))
}

fn until_stamp(value: &str, start: &Stamp) -> Stamp {
    Stamp {
        value: value.to_owned(),
        tz: start.tz.clone(),
        date_only: !value.contains('T'),
    }
}

#[cfg(test)]
#[path = "days_test.rs"]
mod tests;
