//! What went over from the old book of Agents to its mirrors on this computer, and what goes back so that an earlier
//! Tisty holds what the person stopped. Nothing here is for a plugin to call.

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::carried::{Carried, Room, assistant_of, links};
use super::{Ledger, Refused};
use crate::State;
use crate::event::Whose;
use crate::mirror::{Book, DRAWER, Grant, Laid, Pause, Union, Why, named};
use crate::plugin_data::Slot;

const NAMED: &str = "went.json";

/// Kept beside the old book. An earlier Tisty does not know it, so it is still there when the person comes back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Went {
    machine: String,
    /// The links that got the yes the person had already given. Each gets it once, whatever becomes of it later.
    links: BTreeSet<String>,
    /// What the old book held back the last time it went over.
    paused: BTreeSet<Pause>,
}

/// The links that are not set yet, of those with a folder on this computer. One the person took away is not set again,
/// and one that says something else is left as it is.
pub fn unset(rooms: &[Room<'_>], state: &State, whose: &Whose) -> Vec<(String, Option<Union>)> {
    let set: BTreeSet<&str> = (state.mirrors())
        .filter(|one| one.whose == whose)
        .map(|one| one.key)
        .collect();
    (links().mirrors.into_iter())
        .filter(|(key, link)| {
            is_here(rooms, link) && !set.contains(key.as_str()) && !taken_away(state, whose, key)
        })
        .map(|(key, link)| (key, Some(link)))
        .collect()
}

fn taken_away(state: &State, whose: &Whose, key: &str) -> bool {
    let slot = Slot {
        of: None,
        key: key.to_owned(),
    };
    state.plugin_data.last_gone(whose, DRAWER, &slot).is_some()
}

fn is_here(rooms: &[Room<'_>], link: &Union) -> bool {
    (link.to.iter()).any(|to| rooms.iter().any(|one| one.place == to.place))
}

impl Went {
    /// `None` when nobody can tell what went over: begun again, it would give back what the person took away. Neither
    /// the old round nor this goes on until it reads.
    pub fn open(data: &Path, here: &str) -> Option<Self> {
        let fresh = Self {
            machine: here.to_owned(),
            ..Self::default()
        };
        if here.is_empty() {
            return None;
        }
        match std::fs::read(super::folder(data).join(NAMED)) {
            Ok(said) => {
                let one: Self = serde_json::from_slice(&said).ok()?;
                Some(if one.machine == here { one } else { fresh })
            }
            Err(why) if why.kind() == ErrorKind::NotFound => Some(fresh),
            Err(_) => None,
        }
    }

    /// To be kept only once the new book is: cut in between, all of it is done again to the same end.
    pub fn keep(&self, data: &Path) -> Result<(), Refused> {
        let folder = super::folder(data);
        std::fs::create_dir_all(&folder)?;
        let said = serde_json::to_vec(self).map_err(|why| Refused::Io(why.to_string()))?;
        let at = folder.join(NAMED);
        crate::store::write_atomic(&at, &said)?;
        let _ = crate::paths::ours_alone(&at);
        Ok(())
    }

    /// The yes the person gave Agents here, said to each link that reads as this Tisty has it.
    pub fn agree(&mut self, rooms: &[Room<'_>], state: &State, whose: &Whose, book: &mut Book) {
        let links = links();
        for set in state.mirrors().filter(|one| one.whose == whose) {
            let same = links.mirrors.get(set.key) == set.union.as_ref();
            let here = set.union.as_ref().is_some_and(|one| is_here(rooms, one));
            let free = !taken_away(state, whose, set.key) && !self.links.contains(set.key);
            if same && here && free {
                let said = set.print();
                let hands = BTreeSet::new();
                book.grant(&set.name(), Some(Grant { said, hands }));
                self.links.insert(set.key.to_owned());
            }
        }
    }

    /// What the person resumed since the last time stays so, unless the old book holds back something new.
    pub fn carry(&mut self, mut all: Carried, book: &mut Book) {
        let known: BTreeSet<&str> = book.rows().map(|row| row.doc.as_str()).collect();
        // Nobody had answered in the old book, and here it already went out: it was let in on the new side.
        let let_in = |one: &Pause| (one.doc.as_deref()).is_some_and(|doc| known.contains(doc));
        let unsaid = std::mem::take(&mut all.unsaid);
        let held: BTreeSet<Pause> = unsaid.iter().filter(|one| !let_in(one)).cloned().collect();
        let refused = std::mem::take(&mut all.refused);
        let now: BTreeSet<Pause> = refused.iter().chain(&unsaid).cloned().collect();
        all.refused = (refused.into_iter().chain(held))
            .filter(|one| !self.paused.contains(one))
            .collect();
        all.into(book);
        self.paused = now;
    }

    /// Tells the old book all that stands still on the new side. It never gives a permission nor takes one back that
    /// it did not hold itself, so an earlier Tisty may leave more alone than the person asked, and never less.
    pub fn hold_back(
        &self,
        ledger: &mut Ledger,
        rooms: &[Room<'_>],
        (state, whose): (&State, &Whose),
        (book, laid): (&Book, &Laid),
    ) {
        let links = links();
        let went = (links.mirrors.iter()).filter(|(key, _)| self.links.contains(*key));
        let each: Vec<(&str, String, &str)> = went
            .flat_map(|(key, link)| {
                let mirror = named(whose, key);
                (link.to.iter()).map(move |to| (key.as_str(), mirror.clone(), to.place.as_str()))
            })
            .collect();
        for (key, mirror, place) in &each {
            if stopped(mirror, place, state, (book, laid)) {
                shut(ledger, rooms, key, place);
            }
        }
        // A place paused whole is told by its assistant, and says nothing of each document in it.
        let mut alone = book.clone();
        for (_, mirror, place) in &each {
            for place in [None, Some((*place).to_owned())] {
                let whole = Pause {
                    mirror: mirror.clone(),
                    doc: None,
                    place,
                };
                alone.pause(whole, false);
            }
        }
        let ours = super::holding(state);
        for kept in state.docs.values().filter(|one| ours(one)) {
            let doc = kept.id.to_string();
            let mut each = each.iter();
            if each.any(|(_, mirror, place)| alone.paused(mirror, &doc, place)) {
                ledger.refuse(&kept.file);
            }
        }
    }
}

/// Whether nothing at all goes to this place through the link: the person took the link, their yes or the place away,
/// or paused the whole of it.
fn stopped(mirror: &str, place: &str, state: &State, (book, laid): (&Book, &Laid)) -> bool {
    // Whatever it says by now: a later Tisty may have set it anew, and that stops nothing.
    let agreed = (state.mirrors())
        .any(|one| one.name() == mirror && book.granted(mirror, &one.print()).is_some());
    let taken = laid.held.iter().any(|one| {
        one.mirror == mirror
            && one.doc.is_none()
            && one.place.as_deref() == Some(place)
            && matches!(one.why, Why::Unchosen | Why::NotHere)
    });
    // No document has an empty name, so only a pause of the whole place answers to one.
    !agreed || taken || book.paused(mirror, "", place)
}

// An assistant let in only for the skills for all is told no there, where the person sees it and can change it.
fn shut(ledger: &mut Ledger, rooms: &[Room<'_>], key: &str, place: &str) {
    let Some(assistant) = assistant_of(rooms, key, place) else {
        return;
    };
    match ledger.reader_said(assistant) {
        Some(_) if key == "all-skills" => ledger.let_read(assistant, false),
        _ => ledger.turn(assistant, false),
    }
}

#[cfg(test)]
#[path = "went_test.rs"]
mod tests;
