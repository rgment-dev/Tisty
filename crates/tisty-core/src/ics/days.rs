//! What a calendar holds, day by day: one that repeats is told once for each day it falls on.

use std::collections::BTreeSet;

use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use jiff::{Span, ZonedDateTime};

use super::read::{Calendar, Item, Kind, Stamp};
use super::taking::{ended_at, fingerprint};
use super::turns::{Rule, around};
use super::when::{civil, own_zone, when};
use crate::model::DateSpec;

const DAYS_AT_MOST: usize = 20_000;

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

// On this clock, from the calendar of who wrote it.
fn here_at(at: DateTime, zone: Option<&TimeZone>, here: &TimeZone) -> Option<DateTime> {
    let Some(zone) = zone else {
        return Some(at);
    };
    let there = at.to_zoned_datetime(zone.clone()).ok()?;
    Some(there.with_time_zone(here.clone()).datetime())
}

fn told(item: &Item, id: String, start: &DateSpec, end: Option<&DateSpec>, at: DateTime) -> Day {
    let timed = start.has_time;
    let ends = end
        .and_then(|end| at.checked_add(end.at.since(start.at).ok()?).ok())
        // A whole day ends as the next one begins.
        .and_then(|end| match timed {
            true => Some(end),
            false => Some(end.checked_sub(Span::new().days(1)).ok()?.max(at)),
        });
    Day {
        id,
        title: item.summary.clone(),
        starts: said(at, timed),
        ends: ends.map(|one| said(one, timed)),
        place: item.location.clone(),
        text: item.description.clone(),
    }
}

fn falls(all: &[Stamp], at: DateTime, here: &TimeZone) -> bool {
    all.iter()
        .filter_map(|one| when(one, here))
        .any(|one| one.spec.at == at || (!one.spec.has_time && one.spec.at.date() == at.date()))
}

/// None when it holds more than anybody could look at. A repeat that is not followed is told on its first day alone.
pub fn days(calendar: &Calendar, now: &ZonedDateTime) -> Option<Vec<Day>> {
    let here = now.time_zone();
    let (first, last) = around(now.date());
    let mut out: Vec<(DateTime, Day)> = Vec::new();
    let events = || calendar.items.iter().filter(|one| one.kind == Kind::Event);
    let changed: BTreeSet<(String, DateTime)> = events()
        .filter_map(|one| Some((named(one), when(one.replaces.as_ref()?, here)?.spec.at)))
        .collect();
    for item in events() {
        let Some((stamp, start)) = item
            .start
            .as_ref()
            .and_then(|one| Some((one, when(one, here)?)))
        else {
            continue;
        };
        let start = start.spec;
        let end = ended_at(item, here, Some(&start));
        let id = named(item);
        let mut add = |id: String, at: DateTime| {
            out.push((at, told(item, id, &start, end.as_ref(), at)));
            out.len() <= DAYS_AT_MOST
        };
        if let Some(moved) = &item.replaces {
            let from = when(moved, here).map_or(start.at, |one| one.spec.at);
            if !item.cancelled && !add(at_turn(&id, from, start.has_time), start.at) {
                return None;
            }
            continue;
        }
        if item.cancelled {
            continue;
        }
        let own = civil(&stamp.value).unwrap_or(start.at);
        let zone = (!stamp.date_only).then(|| own_zone(stamp)).flatten();
        let rule = item.rule.as_deref().and_then(|one| Rule::read(one, own));
        if rule.is_none() && item.also.is_empty() {
            if !add(id, start.at) {
                return None;
            }
            continue;
        }
        let until = rule
            .as_ref()
            .and_then(|rule| rule.until.as_deref())
            .and_then(|one| when(&until_stamp(one, stamp), here))
            .map(|one| one.spec);
        // A day more, since this clock may be behind the one it was written on.
        let turns = match &rule {
            Some(rule) => rule.turns(own, last.tomorrow().unwrap_or(last)),
            None => vec![own],
        };
        let also = item.also.iter().filter_map(|one| when(one, here));
        let all: BTreeSet<DateTime> = turns
            .into_iter()
            .filter_map(|at| here_at(at, zone.as_ref(), here))
            .filter(|at| {
                until.as_ref().is_none_or(|until| match until.has_time {
                    true => *at <= until.at,
                    false => at.date() <= until.date(),
                })
            })
            .chain(also.map(|one| one.spec.at))
            .filter(|at| (first..=last).contains(&at.date()))
            .filter(|at| !falls(&item.without, *at, here))
            .filter(|at| !changed.contains(&(id.clone(), *at)))
            .collect();
        for at in all {
            if !add(at_turn(&id, at, start.has_time), at) {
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
