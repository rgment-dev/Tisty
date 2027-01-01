//! Who is told that what they watch was saved, and what no event says.

use std::sync::Mutex;

use tauri::{AppHandle, Manager};
use tisty_core::State;
use tisty_core::event::{Layer, OWN, Written};
use tisty_plugin::bridge::holds;
use tisty_plugin::record::Installed;
use tisty_plugin::watching::{DOCS, HISTORY, REACH, REVIEWS, SETTINGS, STORE, SYNC, TASKS};

use crate::plugin_events::{self, Stands};
use crate::plugins::door::reach::doc_within;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::synced::whose;
use crate::plugins::kept::watches::{Watches, moved, wanted};
use crate::plugins::running::settings;
use crate::{Session, held};

const PAST: &str = "history.read";
const WAITING: &str = "reviews.read";
/// Either of them lets a plugin follow what it proposed itself.
const WAITS: [&str; 2] = [WAITING, "reviews.propose"];

/// Says to each plugin that watches that what it reaches was saved, and to no other that anything was. False when it is to be said again.
pub fn tells(
    app: &AppHandle,
    written: &Written,
    before: &Stands,
    states: (&State, &State),
) -> bool {
    let Some(watches) = app.try_state::<Watches>().filter(|all| all.any()) else {
        return true;
    };
    let now = plugin_events::stands(states.1);
    let approved = app.state::<Approved>();
    // What the person lets plugins see of a type of document is of no layer, and reaches them all.
    let judged = plugin_events::types_judged(states);
    let waits = waits_moved(states);
    let paths = held(&app.state::<Mutex<Session>>()).paths.clone();
    let told: Vec<(String, Vec<&'static str>)> = watches
        .plugins()
        .into_iter()
        .filter_map(|id| {
            let record = approved.record(&id)?;
            let layers = plugin_events::touched(&record, written, (before, &now), states);
            let mut areas: Vec<_> = layers.into_iter().map(Layer::name).collect();
            areas.extend(judged.then_some(REACH));
            areas.extend(settings::moved(&paths, states, &record).then_some(SETTINGS));
            areas.extend(kept_moved(states, &record).then_some(STORE));
            let papers = |permission| papers_moved(&record, permission, written, states);
            areas.extend(papers(PAST).then_some(HISTORY));
            let reviews = waits && holds(&record, WAITING) || WAITS.into_iter().any(papers);
            areas.extend(reviews.then_some(REVIEWS));
            (!areas.is_empty()).then_some((id, areas))
        })
        .collect();
    // Read again only once the session they read from holds it too.
    if !told.is_empty() && caught_up(&app.state::<Mutex<Session>>()).is_err() {
        return false;
    }
    for (id, areas) in told {
        watches.owes_links(&id);
        for area in areas {
            moved(app, area, Some(&id));
        }
    }
    true
}

/// Whether what a plugin keeps on every computer is no longer as it was, whoever wrote it and wherever.
fn kept_moved((was, now): (&State, &State), record: &Installed) -> bool {
    let whose = whose(record);
    was.plugin_data.drawer(&whose, OWN) != now.plugin_data.drawer(&whose, OWN)
}

/// Whether a document was written that a permission of its own reaches: who holds it may not read documents, and is told of
/// none. Too much here only reads again, and the page hears nothing when it is as it was.
fn papers_moved(
    record: &Installed,
    permission: &str,
    written: &Written,
    (was, now): (&State, &State),
) -> bool {
    let within = |state: &State| {
        let mut docs = written.docs.iter().filter_map(|id| state.docs.get(id));
        docs.any(|kept| doc_within(state, record, kept, permission))
    };
    holds(record, permission)
        && (written.unread || !written.folders.is_empty() || within(was) || within(now))
}

/// Whether what agents ask to change or to make is no longer what it was: what plugins propose is in no log.
fn waits_moved((was, now): (&State, &State)) -> bool {
    (&was.proposals, &was.drafts) != (&now.proposals, &now.drafts)
}

/// What some answers are made with and no event says: the day, how this computer syncs, and who draws which blocks.
#[derive(Clone, PartialEq)]
struct Around {
    day: jiff::civil::Date,
    sync: Option<tisty_core::config::Sync>,
    diagrams: Option<String>,
    drawers: crate::plugins::kept::drawers::Chosen,
}

#[derive(Default)]
pub struct Surroundings(Option<Around>);

impl Surroundings {
    fn moved(&mut self, now: Option<Around>) -> Vec<&'static str> {
        let was = std::mem::replace(&mut self.0, now.clone());
        let Some(now) = now else {
            return Vec::new();
        };
        // The first look comes after the first read, so all is read once more.
        let differs =
            |of: fn(&Around, &Around) -> bool| was.as_ref().is_none_or(|was| of(was, &now));
        let mut areas = Vec::new();
        if differs(|was, now| was.day != now.day) {
            areas.push(TASKS);
        }
        if differs(|was, now| {
            was.day != now.day || was.diagrams != now.diagrams || was.drawers != now.drawers
        }) {
            areas.push(DOCS);
        }
        if differs(|was, now| was.sync != now.sync) {
            areas.push(SYNC);
        }
        areas
    }

    pub fn look(&mut self, app: &AppHandle) {
        let now = wanted(app).then(|| {
            let session = app.state::<Mutex<Session>>();
            let session = held(&session);
            Around {
                day: crate::today(),
                sync: session.config.sync.clone(),
                diagrams: session.config.plugins_mermaid.clone(),
                drawers: crate::plugins::kept::drawers::Chosen::read(&session.paths.private()),
            }
        });
        for area in self.moved(now) {
            moved(app, area, None);
        }
    }
}

#[cfg(test)]
#[path = "watched_test.rs"]
mod tests;
