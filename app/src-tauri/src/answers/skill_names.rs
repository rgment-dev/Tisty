use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use jiff::tz::TimeZone;
use tisty_core::api::documents::docs::print_of_text;
use tisty_core::api::documents::history::{self, named};
use tisty_core::api::documents::reached_since::as_they_went;
use tisty_core::api::syncing::agents::Card;
use tisty_core::event::DeviceId;
use tisty_core::model::Kept;
use tisty_core::{Event, Op, Paths};

use super::agents_sync::{read_in, tree_of};
use super::skill_meter::{called_in, key};

/// What the names of a skill are told from.
pub(crate) struct Told<'a> {
    pub log: &'a [Event],
    pub paths: &'a Paths,
    pub me: &'a DeviceId,
    pub zone: &'a TimeZone,
    /// The oldest use there may be.
    pub month: Timestamp,
    pub now: Timestamp,
}

/// Each name a skill has had, and when: a use says what was called and not of which document, and whatever had that
/// name before is not this one.
pub(crate) struct Borne {
    names: BTreeMap<String, Span>,
    /// Since when all its uses are known.
    pub known: Timestamp,
    /// When it took a name: what was called so that day may have been another.
    pub turned: Vec<Timestamp>,
}

struct Span {
    from: Timestamp,
    until: Option<Timestamp>,
}

impl Borne {
    pub(crate) fn names(&self) -> impl Iterator<Item = &String> {
        self.names.keys()
    }

    pub(crate) fn had(&self, name: &str, at: Timestamp) -> bool {
        let span = self.names.get(&key(name));
        span.is_some_and(|one| at >= one.from && one.until.is_none_or(|until| at < until))
    }
}

/// What it said from then on, and what it was called by; `None` where that text is not kept.
struct Version {
    from: Timestamp,
    names: Option<BTreeSet<String>>,
}

/// `None` while it is not a skill of this computer.
pub(crate) fn borne(told: &Told<'_>, kept: &Kept, says: &str) -> Option<Borne> {
    let (placed, born) = placed(told.log, kept)?;
    let next = |at: Timestamp| next_day(told.zone, at);
    let mut all = Borne {
        names: BTreeMap::new(),
        known: match born {
            true => placed,
            false => next(placed),
        },
        turned: Vec::new(),
    };
    let mut held: BTreeMap<String, Timestamp> = BTreeMap::new();
    let versions = versions(told, kept, says, placed);
    // What it said before the first that is known is a text that is not kept too.
    let late = |one: &Version| one.from > placed.max(told.month);
    let mut before = versions.first().is_some_and(late).then_some(false);
    for version in versions {
        let Some(names) = version.names else {
            // A text that is not kept neither gives a name nor takes one.
            before = Some(false);
            continue;
        };
        let taken = next(version.from);
        for name in &names {
            if held.contains_key(name) {
                continue;
            }
            let from = match before {
                None => all.known.max(version.from),
                Some(_) => taken,
            };
            held.insert(name.clone(), from);
            match before {
                None => {}
                // One it had and let go of, or one nobody can tell since when it has.
                Some(true) if !all.names.contains_key(name) => all.turned.push(version.from),
                Some(_) => all.known = all.known.max(taken),
            }
        }
        held.retain(|name, from| {
            let still = names.contains(name);
            if !still {
                let until = Some(version.from);
                all.names.insert(name.clone(), Span { from: *from, until });
            }
            still
        });
        before = Some(true);
    }
    let last = held
        .into_iter()
        .map(|(name, from)| (name, Span { from, until: None }));
    all.names.extend(last);
    Some(all)
}

/// Since when it is where the agents of this computer take it from, and whether it was born there.
fn placed(log: &[Event], kept: &Kept) -> Option<(Timestamp, bool)> {
    let above = kept.hung_from.iter().chain(&kept.page_of);
    let ids = above.copied().chain([kept.id]).collect();
    let (mut since, mut left) = (None, false);
    as_they_went(log, &ids, |event, then| {
        let tree = tree_of(then);
        let was = then.docs.get(&kept.id).zip(tree.as_ref());
        since = match was.is_some_and(|(was, tree)| read_in(then, tree, was)) {
            true => since.or_else(|| {
                let made = matches!(event.op, Op::DocAdd { id, .. } if id == kept.id);
                Some((event.timestamp, made && !left))
            }),
            false => {
                left |= since.is_some();
                None
            }
        };
    });
    since
}

fn versions(told: &Told<'_>, kept: &Kept, says: &str, placed: Timestamp) -> Vec<Version> {
    let oldest = placed.max(told.month);
    let now = print_of_text(says);
    let writes = history::logged(told.log, kept.id);
    let named = |text: &str| match Card::of(text) {
        Some(card) if card.computer.as_ref().is_none_or(|one| one == told.me) => {
            called_in(&card, text)
        }
        _ => BTreeSet::new(),
    };
    let unsaid = writes.last().is_none_or(|one| one.print != now);
    let lately = writes.iter();
    let lately = lately.filter(|one| one.replaced.is_none_or(|at| at >= oldest));
    let mut all: Vec<Version> = lately
        .map(|one| Version {
            from: one.wrote.max(placed),
            names: match one.print == now {
                true => Some(named(says)),
                false => named::read(told.paths.data(), &kept.file, &one.print)
                    .and_then(|text| String::from_utf8(text).ok())
                    .map(|text| named(&text)),
            },
        })
        .collect();
    if unsaid {
        all.push(Version {
            from: match writes.is_empty() {
                true => placed,
                false => told.now,
            },
            names: Some(named(says)),
        });
    }
    all
}

/// The midnight after a moment, in the person's own time.
pub(crate) fn next_day(zone: &TimeZone, at: Timestamp) -> Timestamp {
    let day = at.to_zoned_datetime(zone.clone()).date().tomorrow();
    let next = day.and_then(|day| day.at(0, 0, 0, 0).to_zoned_datetime(zone.clone()));
    next.map_or(Timestamp::MAX, |next| next.timestamp())
}
