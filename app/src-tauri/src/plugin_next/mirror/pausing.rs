//! What stands still of the mirrors of a plugin on this computer, and who said so.

use std::sync::Mutex;

use serde::Serialize;
use serde_json::json;
use tisty_core::api::syncing::mirror::{Book, Pause, Set};
use tisty_plugin::calls::mirror::MirrorPause;
use tisty_plugin::calls::things::{Outcome, Thing};
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;
use tisty_plugin::watching::MIRROR;

use super::list::Looked;
use crate::plugin_bridge::{Approved, doc_named};
use crate::plugin_next::live::moved;
use crate::plugin_synced::whose;
use crate::{Answer, Refusal, Session};

/// Who asks. What the person paused goes on only when they say it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    Person,
    Plugin,
}

/// Whether all that goes to a place stands still, or nothing when nothing goes there. One thing alone paused there is
/// not all of it.
pub fn place_paused(session: &Mutex<Session>, plugin: &Installed, place: &str) -> Option<bool> {
    let looked = Looked::of(session);
    let by = whose(plugin);
    let goes = |set: &Set<'_>| *set.whose == by && names(set, place);
    let mut all = looked.state.mirrors().filter(goes).peekable();
    all.peek()?;
    let book = looked.book().ok()?;
    let there = |set: Set<'_>| Pause {
        mirror: set.name(),
        doc: None,
        place: Some(place.to_owned()),
    };
    Some(all.all(|set| book.stands_still(&there(set))))
}

fn names(set: &Set<'_>, place: &str) -> bool {
    let union = set.union.as_ref();
    union.is_some_and(|union| union.to.iter().any(|to| to.place == place))
}

/// Pauses what is asked, or lets it go on. `Waiting` when the person paused it and has not let it go on, and `Unfit`
/// when it is only a part of what is paused. The person's word always stands: to them `Waiting` says that another pause
/// still holds it.
pub fn pause(
    session: &Mutex<Session>,
    record: &Installed,
    asked: &MirrorPause,
    who: Who,
) -> Result<Outcome, Fault> {
    let looked = Looked::of(session);
    let what = named(&looked, record, asked, who)?;
    let machine = looked.machine().ok_or(Refused::Failed)?;
    let on = asked.paused;
    let told = Book::change(&looked.home(), machine, |book| {
        let mut then = book.clone();
        for one in &what {
            match who {
                Who::Person => {
                    let whole = one.doc.is_none() && one.place.is_none();
                    if whole && !on {
                        lets_go(&mut then, &one.mirror);
                    }
                    then.pause(one.clone(), on);
                }
                Who::Plugin => then.pause_aside(one.clone(), on),
            }
        }
        let told = match on {
            false if what.iter().any(|one| then.paused_by_person(one)) => Outcome::Waiting,
            // Refused, it takes back nothing.
            false if what.iter().any(|one| then.stands_still(one)) => match who {
                Who::Person => Outcome::Waiting,
                Who::Plugin => return Err(Refused::Unfit),
            },
            _ => Outcome::Done,
        };
        *book = then;
        Ok(told)
    });
    Ok(told.map_err(|_| Refused::Failed)??)
}

/// All the plugin paused of a mirror goes on with it. What the person paused of it apart does not.
fn lets_go(book: &mut Book, mirror: &str) {
    let its = book.pauses_of(mirror).filter(|(_, person)| !person);
    let its: Vec<Pause> = its.map(|(one, _)| one.clone()).collect();
    for one in its {
        book.pause_aside(one, false);
    }
}

fn named(
    looked: &Looked,
    record: &Installed,
    asked: &MirrorPause,
    who: Who,
) -> Result<Vec<Pause>, Fault> {
    let (state, by) = (&looked.state, whose(record));
    let place = asked.place.0.as_ref().map(|one| one.as_str().to_owned());
    let doc = match &asked.of.0 {
        None => None,
        Some(Thing::Doc {
            doc,
            entry: None,
            version: None,
        }) => {
            let seen = |kept: &&_| who == Who::Person || super::seen_by(state, record, kept);
            let kept = doc_named(state, doc.as_str()).filter(seen);
            Some(kept.ok_or(Refused::Missing)?.id.to_string())
        }
        Some(_) => return Err(Fault::invalid("of")),
    };
    let what: Vec<_> = (state.mirrors())
        .filter(|set| *set.whose == by)
        .filter(|set| (asked.mirror.0.as_ref()).is_none_or(|key| key.as_str() == set.key))
        .filter(|set| place.as_deref().is_none_or(|place| names(set, place)))
        .map(|set| Pause {
            mirror: set.name(),
            doc: doc.clone(),
            place: place.clone(),
        })
        .collect();
    match what.is_empty() && (asked.mirror.0.is_some() || place.is_some()) {
        true => Err(Refused::Missing.into()),
        false => Ok(what),
    }
}

/// All that goes to one place, as the menu of a card offers to pause it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Going {
    /// What the person knows the place by.
    title: String,
    paused: bool,
}

/// Nothing where no mirror of the plugin goes, or while the person has not chosen where that is.
fn going(session: &Mutex<Session>, record: &Installed, place: &str) -> Option<Going> {
    let paused = place_paused(session, record, place)?;
    let private = Looked::of(session).paths.private();
    let all = crate::plugin_placed::read(&private, &record.id).ok()?;
    let title = all.get(place)?.title.clone();
    Some(Going { title, paused })
}

fn turned(session: &Mutex<Session>, record: &Installed, place: &str, on: bool) -> Answer<()> {
    let asked = serde_json::from_value(json!({ "place": place, "paused": on }))
        .map_err(|_| Refusal::of("invalid"))?;
    match pause(session, record, &asked, Who::Person).map_err(|why| why.why) {
        Ok(Outcome::Done) => Ok(()),
        // It goes on only once what holds more than this place does.
        Ok(_) => Err(Refusal::of("pluginPlaceHeld")),
        Err(Refused::Missing) => Err(Refusal::of("gone")),
        Err(_) => Err(Refusal::of("unwritable")),
    }
}

#[tauri::command(async)]
pub fn plugin_placed_going(
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
    place: String,
) -> Answer<Option<Going>> {
    let record = approved.record(&id).ok_or_else(|| Refusal::of("stopped"))?;
    crate::plugin_bridge::caught_up(&session).map_err(|_| Refusal::of("unreadable"))?;
    Ok(going(&session, &record, &place))
}

/// The person's own pause, which the plugin does not take back.
#[tauri::command(async)]
pub fn plugin_placed_pause(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
    place: String,
    paused: bool,
) -> Answer<()> {
    let record = approved.record(&id).ok_or_else(|| Refusal::of("stopped"))?;
    crate::plugin_bridge::caught_up(&session).map_err(|_| Refusal::of("unreadable"))?;
    let told = turned(&session, &record, &place, paused);
    moved(&app, MIRROR, Some(&id));
    crate::plugin_mirroring::noted(&app);
    told
}

#[cfg(test)]
#[path = "pausing_test.rs"]
mod tests;
