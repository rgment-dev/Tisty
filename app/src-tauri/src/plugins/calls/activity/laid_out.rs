use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use tisty_core::api::mcp::hook_meter;
use tisty_core::api::mcp::hook_runs::Call as Run;
use tisty_plugin::calls::activity::{
    Activity, ActivityDay, ActivityShare, Deed, DeedKind, EndShare, MOST_SHARES, MOST_SLOWEST,
    RunEnd,
};
use tisty_plugin::calls::things::Maker;

use super::facts::{Fact, Facts};
use super::weighed;
use super::window::Window;

/// What those with the same key add up to, the most first.
fn shared<'f, K: Ord>(
    all: &'f [Fact<'_>],
    key: impl Fn(&'f Fact<'_>) -> Option<K>,
    named: impl Fn(&'f Fact<'_>) -> (Option<String>, Option<Maker>),
) -> Vec<ActivityShare> {
    struct Sum<'f, 'a> {
        one: &'f Fact<'a>,
        times: u32,
        stopped: Option<u32>,
        took_ms: u64,
    }
    let mut by: BTreeMap<K, Sum<'f, '_>> = BTreeMap::new();
    for one in all {
        let Some(key) = key(one) else {
            continue;
        };
        let sum = by.entry(key).or_insert(Sum {
            one,
            times: 0,
            stopped: None,
            took_ms: 0,
        });
        sum.times += 1;
        if let Some(stopped) = one.stopped() {
            *sum.stopped.get_or_insert(0) += u32::from(stopped);
        }
        sum.took_ms = sum.took_ms.saturating_add(one.took().unwrap_or(0));
    }
    let mut by: Vec<Sum<'f, '_>> = by.into_values().collect();
    by.sort_by_key(|sum| std::cmp::Reverse(sum.times));
    by.into_iter()
        .take(MOST_SHARES)
        .map(|sum| {
            let (name, kind) = named(sum.one);
            ActivityShare {
                name,
                kind,
                times: sum.times,
                stopped: sum.stopped,
                took_ms: sum.took_ms,
            }
        })
        .collect()
}

fn slowest(all: &[Fact<'_>]) -> Vec<Deed> {
    let mut timed: Vec<&Fact> = all.iter().filter(|one| one.took().is_some()).collect();
    timed.sort_by_key(|one| std::cmp::Reverse(one.took()));
    let slowest = timed.into_iter().take(MOST_SLOWEST);
    slowest.map(Fact::deed).collect()
}

/// How long they usually take and how long the slow ones do.
fn speed(all: &[Fact<'_>], window: &Window, now: Timestamp) -> (Option<u64>, Option<u64>) {
    let runs = all.iter().filter_map(|one| one.run).collect();
    let meter = hook_meter::measured_as_one("", runs, now, &window.zone);
    meter.map_or((None, None), |meter| {
        (meter.times.typical_ms, meter.times.slow_ms)
    })
}

fn ends(all: &[Fact<'_>]) -> Vec<EndShare> {
    let mut by: BTreeMap<RunEnd, u32> = BTreeMap::new();
    for run in all.iter().filter_map(|one| one.run) {
        *by.entry(weighed::end_of(run.outcome())).or_default() += 1;
    }
    by.into_iter()
        .map(|(ended, times)| EndShare { ended, times })
        .collect()
}

pub(super) fn laid_out(mut facts: Facts<'_>, window: &Window, now: Timestamp) -> Activity {
    facts.all.retain(|one| window.holds(one.at));
    facts.all.sort_by_key(|one| std::cmp::Reverse(one.at));
    let today = window.day_of(now);
    let known = |since: Option<Timestamp>, day: Date| {
        let first = window.day_of(since?);
        (first..=today).contains(&day).then_some(0)
    };
    let mut days: BTreeMap<Date, ActivityDay> = window
        .days()
        .map(|day| {
            let empty = ActivityDay {
                day: day.to_string(),
                changes: known(facts.changed, day),
                reads: known(facts.read, day),
                runs: known(facts.ran, day),
                failed: known(facts.ran, day),
                stopped: known(facts.ran, day).filter(|_| facts.stops),
                took_ms: known(facts.ran, day).map(u64::from),
                words: facts.words.get(&day).copied(),
            };
            (day, empty)
        })
        .collect();
    let add = |many: &mut Option<u32>| *many = Some(many.unwrap_or(0) + 1);
    for one in &facts.all {
        let Some(day) = days.get_mut(&window.day_of(one.at)) else {
            continue;
        };
        add(match one.kind {
            DeedKind::Changed => &mut day.changes,
            DeedKind::Read => &mut day.reads,
            DeedKind::Ran => &mut day.runs,
        });
        if one.failed {
            add(&mut day.failed);
        }
        if let Some(stopped) = one.stopped() {
            *day.stopped.get_or_insert(0) += u32::from(stopped);
        }
        if let Some(took) = one.took() {
            day.took_ms = Some(day.took_ms.unwrap_or(0).saturating_add(took));
        }
    }
    for at in &facts.turned {
        if let Some(day) = days.get_mut(&window.day_of(*at)) {
            day.reads = None;
        }
    }
    let who = shared(
        &facts.all,
        |one| (one.kind != DeedKind::Changed).then(|| one.by.key()),
        |one| {
            let by = one.by.named();
            (by.name, Some(by.kind))
        },
    );
    let about = shared(
        &facts.all,
        |one| one.run.map(Run::tool),
        |one| (one.run.and_then(Run::tool).map(str::to_owned), None),
    );
    let places = shared(
        &facts.all,
        |one| one.run.map(Run::distro),
        |one| {
            let id = one.run.and_then(Run::distro);
            let named = |id: &str| crate::wiring::distro_named(id).unwrap_or_else(|| id.to_owned());
            (id.map(named), None)
        },
    );
    let (slowest, ends) = (slowest(&facts.all), ends(&facts.all));
    let (typical_ms, slow_ms) = speed(&facts.all, window, now);
    Activity {
        since: facts.ran.or(facts.read).map(|at| at.to_string()),
        unseen: facts.unseen,
        days: days.into_values().collect(),
        latest: facts
            .all
            .iter()
            .take(window.latest)
            .map(Fact::deed)
            .collect(),
        slowest,
        typical_ms,
        slow_ms,
        ends,
        who,
        about,
        places,
        now: facts.now,
        notes: facts.notes,
        score: facts.score,
        parts: facts.parts,
        versions: facts.versions,
    }
}
