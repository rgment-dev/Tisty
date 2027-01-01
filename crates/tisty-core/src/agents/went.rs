//! What went over from the old book of Agents to its mirrors on this computer, and what goes back so that an earlier
//! Tisty holds what the person stopped. Nothing here is for a plugin to call.

use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::carried::{
    Carried, FOR_ALL, Old, Room, SHARED, assistant_of, carried, links, room, turned_off,
};
use super::homes::KNOWN;
use super::{Ledger, Refused};
use crate::State;
use crate::event::Whose;
use crate::linked::{Fault, shelved, shelved_too, shown};
use crate::mirror::{Book, DRAWER, Grant, Laid, Pause, Target, Union, Unread, Why, named, signed};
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
    /// The rules for every assistant the person had let out in the old book by then.
    let_out: BTreeSet<Pause>,
    /// The places that went over, with their copies: each once, so what the person throws away later does not come back.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    copied: BTreeSet<String>,
    /// The assistant each link of the shared folder went by the last time it was looked at.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    shared: BTreeMap<String, String>,
}

/// The links that are not set yet, of those with a folder on this computer. One the person took away is not set again,
/// and one that says something else is left as it is.
pub fn unset(
    ledger: &Ledger,
    rooms: &[Room<'_>],
    state: &State,
    whose: &Whose,
) -> Vec<(String, Option<Union>)> {
    if !ledger.consented() {
        return Vec::new();
    }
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

/// Whether the old round is still the one that writes here, so the mirrors of Agents stand still. Always one of the two.
pub fn not_yet(ledger: &Ledger) -> bool {
    ledger.consented() && !ledger.went_over()
}

/// Goes over whole on this computer, once the links are set, and gives back the old book as it was left. `None` leaves
/// the old round going, and all of it is done again to the same end. `lay` looks at the files with that book.
pub fn go_over(
    old: &Old<'_>,
    state: &State,
    (data, home, here): (&Path, &Path, &str),
    lay: &dyn Fn(&Book) -> Laid,
) -> Option<Ledger> {
    over(old, state, (data, home, here), lay, Stage::Over)
}

/// The person removed Agents, or took one place away from it: what they had said yes to in the old book is asked again
/// if it ever comes back.
pub fn spent(home: &Path, here: &str, whose: &Whose, place: Option<&str>) -> Result<(), Unread> {
    let done = Book::change(home, here, |book| {
        for (key, link) in links().mirrors {
            let mirror = named(whose, &key);
            if place.is_none() {
                book.never_began(&mirror, None);
            }
            let to = link.to.iter().map(|to| to.place.as_str());
            for one in to.filter(|one| place.is_none_or(|place| place == *one)) {
                book.never_began(&mirror, Some(one));
            }
        }
    });
    match done {
        Err(Unread::Damaged) => Ok(()),
        told => told,
    }
}

/// The last thing kept before it is cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    #[cfg(test)]
    Nothing,
    Book,
    Went,
    Over,
}

// The mark that stops the old round is written last, and only over the old book as it was read.
fn over(
    old: &Old<'_>,
    state: &State,
    (data, home, here): (&Path, &Path, &str),
    lay: &dyn Fn(&Book) -> Laid,
    until: Stage,
) -> Option<Ledger> {
    let reaches = |stage: Stage| (until >= stage).then_some(());
    let agents = super::folder(data);
    let mut went = Went::open(data, here)?;
    if !old.ledger.consented() {
        return None;
    }
    // Until it is over the old round writes, and what it keeps of each file goes along too.
    went.copied.clear();
    reaches(Stage::Book)?;
    let carried = Book::change(home, here, |book| {
        went.agree(old.ledger, old.rooms, (state, old.whose), book);
        let laid = lay(book);
        went.carry(carried(old, state, &laid)?, book);
        Some(laid)
    });
    let laid = carried.ok()??;
    for one in old.rooms {
        went.copy((&agents, home), one, (&laid, old.whose)).ok()?;
    }
    reaches(Stage::Went)?;
    went.keep(data).ok()?;
    reaches(Stage::Over)?;
    let mut ledger = Ledger::whole(data, here)?;
    if ledger != *old.ledger {
        return None;
    }
    ledger.go_over();
    ledger.keep(data).ok()?;
    Some(ledger)
}

/// Ends, in each place that could not be opened the day it went over, what was left to do there: its yes, what each file
/// said, what was off and its copies. Each place goes once, the first time it can, and nothing the person changed since is
/// said again. Gives back what signs the files of those still to go, which no round may write before. `None` when nobody
/// can tell which went. `opened` are the places that open now, looked at before `old.rooms` were: one that opens and has
/// no room is none the old round knew, so nothing of it is waited for.
pub fn arrive(
    old: &Old<'_>,
    state: &State,
    (data, home, here): (&Path, &Path, &str),
    lay: &dyn Fn(&Book) -> Laid,
    opened: &BTreeSet<String>,
) -> Option<BTreeSet<String>> {
    if !old.ledger.consented() || !old.ledger.went_over() {
        return Some(BTreeSet::new());
    }
    let mut went = Went::open(data, here)?;
    let book = Book::open(home, here).ok()?;
    if went.lacks(old, state, opened, &book) {
        let before = went.links.clone();
        let laid = Book::change(home, here, |book| {
            went.agree(old.ledger, old.rooms, (state, old.whose), book);
            let agreed = went.links.difference(&before);
            let agreed = agreed.map(|key| named(old.whose, key)).collect();
            let laid = lay(book);
            let new = old.rooms.iter().map(|one| one.place);
            let new = new.filter(|place| !went.copied.contains(*place));
            let new = new.filter_map(|place| Some((place, laid.led(old.whose, place)?)));
            let new = new.collect();
            let mut all = carried(old, state, &laid)?;
            all.only(&new, &agreed);
            for held in [&mut all.stopped, &mut all.refused, &mut all.unsaid] {
                held.retain(|one| !went.paused.contains(one));
            }
            let held = all.stopped.iter().chain(&all.refused).chain(&all.unsaid);
            went.paused.extend(held.cloned());
            all.into(book);
            Some(laid)
        });
        let laid = laid.ok()??;
        for one in old.rooms {
            // One whose copies cannot be read now is still to go, and holds back no other.
            let _ = went.copy((&super::folder(data), home), one, (&laid, old.whose));
        }
        went.keep(data).ok()?;
    }
    let waits = |place: &str| {
        let known = !opened.contains(place) || room(old.rooms, place).is_some();
        known && !went.copied.contains(place)
    };
    let mut left = BTreeSet::new();
    for (key, link) in &links().mirrors {
        let mirror = named(old.whose, key);
        let places = link.to.iter().map(|to| to.place.as_str());
        left.extend(
            places
                .filter(|one| waits(one))
                .map(|one| signed(&mirror, one)),
        );
    }
    Some(left)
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

    pub(super) fn paused(&self) -> impl Iterator<Item = &Pause> {
        self.paused.iter()
    }

    /// Whether the shared folder went by another assistant the last time it was looked at.
    fn passes(&self, rooms: &[Room<'_>], key: &str, place: &str) -> bool {
        let was = self.shared.get(key).filter(|_| place == SHARED);
        was.is_some_and(|was| assistant_of(rooms, key, place) != Some(was))
    }

    /// Notes who each link of the shared folder goes by now, and gives back what was noted before.
    pub(super) fn shares(&mut self, now: BTreeMap<String, String>) -> BTreeMap<String, String> {
        std::mem::replace(&mut self.shared, now)
    }

    /// Nothing went, for whoever asks from now on.
    pub(super) fn forget(data: &Path) -> std::io::Result<()> {
        match std::fs::remove_file(super::folder(data).join(NAMED)) {
            Err(why) if why.kind() != ErrorKind::NotFound => Err(why),
            _ => Ok(()),
        }
    }

    /// Whether some place that opens now is still to go. One whose links the person took away has nothing to say.
    fn lacks(&self, old: &Old<'_>, state: &State, opened: &BTreeSet<String>, book: &Book) -> bool {
        let links = links();
        let its = state.mirrors().filter(|set| set.whose == old.whose);
        let goes = its.filter(|set| {
            let same = links.mirrors.get(set.key) == set.union.as_ref();
            let free = !taken_away(state, old.whose, set.key) && !self.links.contains(set.key);
            book.granted(&set.name(), &set.print()).is_some() || (same && free)
        });
        let to: BTreeSet<String> = goes
            .filter_map(|set| set.union)
            .flat_map(|union| union.to.into_iter().map(|to| to.place))
            .collect();
        old.rooms.iter().any(|one| {
            let left = !self.copied.contains(one.place) && opened.contains(one.place);
            left && to.contains(one.place)
        })
    }

    /// The copies of every file in a place, which the mirrors may spell another way. Also of one nobody writes now: turned
    /// on again, or taken by another document, they are still there. A place that cannot be opened keeps them for later.
    fn copy(
        &mut self,
        (agents, home): (&Path, &Path),
        room: &Room<'_>,
        (laid, whose): (&Laid, &Whose),
    ) -> Result<(), Fault> {
        let Some(root) = laid
            .led(whose, room.place)
            .filter(|_| !self.copied.contains(room.place))
        else {
            return Ok(());
        };
        for was in shelved(agents) {
            if let Ok(inside) = was.strip_prefix(room.root) {
                let now = root.join(inside.components().collect::<PathBuf>());
                shelved_too((agents, &was), (home, &now))?;
            }
        }
        self.copied.insert(room.place.to_owned());
        Ok(())
    }

    /// The yes the person gave Agents here, said to each link that reads as this Tisty has it.
    pub fn agree(
        &mut self,
        ledger: &Ledger,
        rooms: &[Room<'_>],
        (state, whose): (&State, &Whose),
        book: &mut Book,
    ) {
        if !ledger.consented() {
            return;
        }
        let links = links();
        for set in state.mirrors().filter(|one| one.whose == whose) {
            let same = links.mirrors.get(set.key) == set.union.as_ref();
            let here = set.union.as_ref().is_some_and(|one| is_here(rooms, one));
            let free = !taken_away(state, whose, set.key) && !self.links.contains(set.key);
            if same && here && free {
                let said = set.print();
                let grant = Grant {
                    said,
                    ..Grant::default()
                };
                book.began(&set.name(), grant);
                self.links.insert(set.key.to_owned());
            }
            if same && !taken_away(state, whose, set.key) {
                self.led(
                    &set.name(),
                    set.union.iter().flat_map(|one| &one.to),
                    rooms,
                    book,
                );
            }
        }
    }

    /// The person gave it for the folders the old round had: a place that leads elsewhere now asks them. One that cannot
    /// be opened yet gets it when it arrives.
    fn led<'a>(
        &self,
        mirror: &str,
        to: impl Iterator<Item = &'a Target>,
        rooms: &[Room<'_>],
        book: &mut Book,
    ) {
        for place in to.map(|one| one.place.as_str()) {
            let old = room(rooms, place).filter(|_| !self.copied.contains(place));
            if let Some(root) = old.and_then(|one| one.root.canonicalize().ok()) {
                // As a round spells it, or the yes would be of another folder.
                book.began_at(mirror, place, shown(&root).into());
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
        let mut stopped = std::mem::take(&mut all.stopped);
        let refused = std::mem::take(&mut all.refused);
        for (one, let_out) in &all.for_all {
            match let_out {
                true => drop(self.let_out.insert(one.clone())),
                // Taken back in an earlier Tisty, which the new book cannot tell from one let out here since.
                false if self.let_out.remove(one) => drop(stopped.insert(one.clone())),
                false => {}
            }
        }
        let now = stopped.iter().chain(&refused).chain(&unsaid);
        let now: BTreeSet<Pause> = now.cloned().collect();
        let new = |one: &Pause| !self.paused.contains(one);
        all.stopped = stopped.into_iter().filter(new).collect();
        all.refused = refused.into_iter().chain(held).filter(new).collect();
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
        let each: Vec<(&str, String, &str)> = (links.mirrors.iter())
            .flat_map(|(key, link)| {
                let mirror = named(whose, key);
                (link.to.iter()).map(move |to| (key.as_str(), mirror.clone(), to.place.as_str()))
            })
            .collect();
        // A place paused whole is told by its assistant, and what the old book held back first it still does.
        let mut alone = book.clone();
        // A switch already says it there, and nobody else who reads that folder was turned off for it.
        let mut by_place = book.clone();
        for one in turned_off(ledger, rooms, whose) {
            by_place.pause_aside(one, false);
        }
        for one in &self.paused {
            alone.pause(one.clone(), false);
        }
        for (key, mirror, place) in &each {
            // Not there never was the person's doing: only what had a folder can have lost it.
            let taken = room(rooms, place).is_some() && is_taken(laid, mirror, place);
            let agreed = (state.mirrors())
                .any(|one| one.name() == *mirror && book.granted(mirror, &one.print()).is_some());
            let went = self.links.contains(*key);
            let given_up = !agreed && (went || taken_away(state, whose, key));
            // No document has an empty name, so only a pause of the whole place answers to one. What stands still there for
            // whoever read it before says nothing of who reads it now, until the next round hands it over.
            let still = by_place.paused(mirror, "", place) && !self.passes(rooms, key, place);
            if given_up || (self.copied.contains(*place) && taken) || still {
                shut(ledger, rooms, key, place);
            }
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
            // The old book holds back by itself a rule nobody let out there.
            let told = |key: &str| key != FOR_ALL || ledger.rule_taken(&kept.file);
            let mut each = each.iter().filter(|(key, _, _)| told(key));
            if each.any(|(_, mirror, place)| alone.paused(mirror, &doc, place)) {
                ledger.refuse(&kept.file);
            }
        }
    }
}

/// Whether the person took this place away from the link on this computer.
fn is_taken(laid: &Laid, mirror: &str, place: &str) -> bool {
    laid.held.iter().any(|one| {
        one.mirror == mirror
            && one.doc.is_none()
            && one.place.as_deref() == Some(place)
            && matches!(one.why, Why::Unchosen | Why::NotHere)
    })
}

// An assistant let in only for the skills for all is told no there, where the person sees it and can change it.
fn shut(ledger: &mut Ledger, rooms: &[Room<'_>], key: &str, place: &str) {
    for assistant in assistants(rooms, key, place) {
        match ledger.reader_said(assistant) {
            Some(_) if key == "all-skills" => ledger.let_read(assistant, false),
            _ => ledger.turn(assistant, false),
        }
    }
}

/// Whoever a link writes for, also with their folder away: it may be back when an earlier Tisty looks.
pub(super) fn assistants<'a>(
    rooms: &'a [Room<'a>],
    key: &'a str,
    place: &'a str,
) -> BTreeSet<&'a str> {
    let known = |one: &&str| KNOWN.contains(one);
    let own = key.split('-').next().filter(known);
    let shared = match own.is_some_and(|one| room(rooms, one).is_some()) {
        true => None,
        false => (room(rooms, place).map(|one| one.assistant))
            .or_else(|| Some(place).filter(|one| own.is_none() && known(one))),
    };
    own.into_iter().chain(shared).collect()
}

#[cfg(test)]
#[path = "went_test.rs"]
mod tests;
