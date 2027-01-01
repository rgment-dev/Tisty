//! How the switches of Agents and the pauses of its mirrors say the same, whichever of the two the person changed. What
//! they paused by hand is never let go on here.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::carried::{Room, SHARED, assistant_of, links, room, switch, turned_off};
use super::went::assistants;
use super::{Ledger, Target, Went};
use crate::State;
use crate::event::Whose;
use crate::mirror::{Book, Pause, named};

pub struct Switches<'a> {
    pub whose: &'a Whose,
    pub state: &'a State,
    pub rooms: &'a [Room<'a>],
    pub targets: &'a [Target],
    pub went: &'a Went,
}

impl Switches<'_> {
    /// All that the switch of an assistant stops, or with none that of all of them. It counts each document that stopped
    /// by itself on going over, in a place that goes by another assistant, and none the person holds back.
    pub fn stops(&self, assistant: Option<&str>, book: &Book) -> BTreeSet<Pause> {
        let mut all = switch(self.rooms, self.whose, assistant);
        let alone = self.went.paused().filter(|one| {
            let said = assistant.zip(one.doc.as_deref()).zip(one.place.as_deref());
            said.is_some_and(|((by, doc), place)| self.is_of(by, doc, place))
                && !book.paused_by_person(one)
        });
        all.extend(alone.cloned());
        all
    }

    fn is_of(&self, assistant: &str, doc: &str, place: &str) -> bool {
        let kept = doc.parse().ok().and_then(|id| self.state.docs.get(&id));
        let Some((kept, room)) = kept.zip(room(self.rooms, place)) else {
            return false;
        };
        self.targets.iter().any(|one| {
            one.assistant == assistant
                && one.at.starts_with(room.root)
                && one.pieces.iter().any(|piece| piece.file() == kept.file)
        })
    }

    /// Turns on each switch whose pauses the person let go on in the mirrors, once none of those they can see is left.
    /// `reached` is what they let go on. Whether it turned on any.
    pub fn resumed(
        &self,
        ledger: &mut Ledger,
        book: &mut Book,
        reached: &dyn Fn(&Pause) -> bool,
    ) -> bool {
        let set = self.set();
        let each: Vec<String> = ledger.off().map(str::to_owned).collect();
        let all = ledger.is_all_off().then_some(None);
        let mut turned = false;
        for one in each.iter().map(|one| Some(one.as_str())).chain(all) {
            let stops = self.stops(one, book);
            // With its folder away it has places nobody sees now, and its own switch is still told there.
            let away = one.is_some_and(|one| !self.rooms.iter().any(|room| room.assistant == one));
            let mut left = stops.iter().filter(|one| away || set.contains(&one.mirror));
            let left = left.any(|one| book.stands_still(one));
            let told = one.map(|one| self.told_by(one)).unwrap_or_default();
            let mut seen = stops.iter().chain(&told);
            let went_on = seen
                .any(|one| set.contains(&one.mirror) && reached(one) && !book.stands_still(one));
            if left || !went_on {
                continue;
            }
            match one {
                Some(one) => ledger.turn(one, true),
                None => ledger.turn_all(true),
            }
            for one in stops {
                book.pause_aside(one, false);
            }
            turned = true;
        }
        turned
    }

    /// In how many mirrors some of what a switch stops still stands still, once the rest goes on. None while it all does.
    pub fn left(&self, assistant: Option<&str>, book: &Book) -> usize {
        let set = self.set();
        let stops = self.stops(assistant, book);
        let here = stops.iter().filter(|one| set.contains(&one.mirror));
        let (still, going): (Vec<_>, Vec<_>) = here.partition(|one| book.stands_still(one));
        let still: BTreeSet<&str> = still.iter().map(|one| one.mirror.as_str()).collect();
        if going.is_empty() { 0 } else { still.len() }
    }

    /// Whether a switch still off is what holds any of those: only the person lets them go on.
    pub fn holds(&self, ledger: &Ledger, book: &Book, asked: &dyn Fn(&Pause) -> bool) -> bool {
        let set = self.set();
        let all = turned_off(ledger, self.rooms, self.whose);
        (all.iter()).any(|one| set.contains(&one.mirror) && asked(one) && book.stands_still(one))
    }

    /// The assistants with something the person paused by hand, be it one document, but for what was held back for them on
    /// going over.
    pub fn paused_by_hand<'a>(&self, all: &BTreeSet<&'a str>, book: &Book) -> Vec<&'a str> {
        let held: BTreeSet<&Pause> = self.went.paused().collect();
        let theirs = |one: &Pause| {
            let pauses = book.pauses_of(&one.mirror);
            let mut pauses = pauses.filter(|(by, person)| *person && !held.contains(by));
            pauses.any(|(by, _)| by.place.is_none() || by.place == one.place)
        };
        let paused = |by: &&&str| switch(self.rooms, self.whose, Some(by)).iter().any(theirs);
        all.iter().filter(paused).copied().collect()
    }

    fn set(&self) -> BTreeSet<String> {
        self.state.mirrors().map(|one| one.name()).collect()
    }

    /// The whole places that turn that assistant off when they stand still, though its switch does not stop them all.
    fn told_by(&self, assistant: &str) -> BTreeSet<Pause> {
        let links = links();
        let all = (links.mirrors.iter())
            .flat_map(|(key, link)| link.to.iter().map(move |to| (key, to.place.as_str())));
        all.filter(|(key, place)| assistants(self.rooms, key, place).contains(assistant))
            .map(|(key, place)| whole(self.whose, key, place))
            .collect()
    }
}

fn whole(whose: &Whose, key: &str, place: &str) -> Pause {
    Pause {
        mirror: named(whose, key),
        doc: None,
        place: Some(place.to_owned()),
    }
}

/// When what is in the shared folder goes by another assistant since the last time, it stands still there only if that one
/// is off. `None` when it could not be told.
pub fn handed_over(
    (ledger, rooms, whose): (&Ledger, &[Room<'_>], &Whose),
    (data, home, here): (&Path, &Path, &str),
) -> Option<()> {
    if !ledger.went_over() || room(rooms, SHARED).is_none() {
        return Some(());
    }
    let links = links();
    let goes = links.mirrors.iter().filter(|(_, link)| {
        let mut to = link.to.iter();
        to.any(|to| to.place.as_str() == SHARED)
    });
    let now: BTreeMap<String, String> = goes
        .filter_map(|(key, _)| Some((key.clone(), assistant_of(rooms, key, SHARED)?.to_owned())))
        .collect();
    let mut went = Went::open(data, here)?;
    let before = went.shares(now.clone());
    if before == now {
        return Some(());
    }
    let moved = now.iter().filter(|(key, by)| before.get(*key) != Some(*by));
    Book::change(home, here, |book| {
        for (key, by) in moved {
            book.pause_aside(whole(whose, key, SHARED), ledger.is_off(by));
        }
    })
    .ok()?;
    went.keep(data).ok()
}
