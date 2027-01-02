//! What stands still of the mirrors of a plugin on this computer, and who said so.

use std::sync::Mutex;

use jiff::Timestamp;
use tisty_core::api::syncing::mirror::{Book, Pause, RELEASED, Released, Set};
use tisty_plugin::calls::mirror::MirrorPause;
use tisty_plugin::calls::things::Outcome;
use tisty_plugin::calls::{Fault, Refused};

use crate::plugins::kept::mirrors::Mirrored;
use crate::plugins::kept::mirrors::list::Looked;
use crate::{Refusal, Session, held};

/// Who asks. What the person paused goes on only when they say it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    Person,
    Plugin,
}

/// Whether all that goes to a place stands still, or nothing when nothing goes there. One thing alone paused there is
/// not all of it.
pub fn place_paused(session: &Mutex<Session>, plugin: &dyn Mirrored, place: &str) -> Option<bool> {
    let looked = Looked::of(session);
    let by = plugin.whose();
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
    plugin: &dyn Mirrored,
    asked: &MirrorPause,
    who: Who,
) -> Result<Outcome, Fault> {
    let looked = Looked::of(session);
    let what = named(&looked, plugin, asked, who)?;
    let machine = looked.machine().ok_or(Refused::Failed)?;
    let on = asked.paused;
    let back = who == Who::Person && !on;
    let said = back.then(|| released(session, plugin, (&what, false)));
    let said = said.transpose()?;
    let told = Book::change(&looked.home(), machine, |book| {
        let mut then = book.clone();
        if let Some(said) = said {
            then.releases(said);
        }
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

/// Says to every computer that the person takes those out of their mirrors, or lets them back in, and gives back all that
/// is out by then.
fn released(
    session: &Mutex<Session>,
    plugin: &dyn Mirrored,
    what: (&[Pause], bool),
) -> Result<Released, Fault> {
    let mut now = held(session);
    let (at, by) = (Timestamp::now(), now.config.device_id.clone());
    let ops = now.state.releasing(&by, at, &plugin.whose(), what);
    let ops = ops.map_err(|_| Refused::Failed)?;
    plugin.store().keep(&mut now, RELEASED, at, ops)?;
    Ok(now.state.released())
}

/// Takes those out of their mirrors with their files as they are, on every computer, until the person lets them back in.
pub(crate) fn release(
    session: &Mutex<Session>,
    plugin: &dyn Mirrored,
    what: &[Pause],
) -> Result<(), Fault> {
    let looked = Looked::of(session);
    let machine = looked.machine().ok_or(Refused::Failed)?;
    let said = released(session, plugin, (what, true))?;
    let told = Book::change(&looked.home(), machine, |book| book.releases(said));
    told.map(drop).map_err(|_| Refused::Failed.into())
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
    plugin: &dyn Mirrored,
    asked: &MirrorPause,
    who: Who,
) -> Result<Vec<Pause>, Fault> {
    let (state, by) = (&looked.state, plugin.whose());
    let place = asked.place.0.as_ref().map(|one| one.as_str().to_owned());
    let seen = |kept: &_| who == Who::Person || plugin.knows_of(state, kept);
    let of = asked.of.0.as_ref();
    let of = of.map(|of| crate::plugins::kept::mirrors::allowed::one_of(looked, plugin, of, &seen));
    let doc = of.transpose()?.map(|of| of.to_string());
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

pub(crate) fn unkept(why: &Fault) -> Refusal {
    Refusal::of(match why.why {
        Refused::Missing => "gone",
        _ => "unwritable",
    })
}

#[cfg(test)]
#[path = "pausing_test.rs"]
mod tests;
