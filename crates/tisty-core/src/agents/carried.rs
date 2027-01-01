//! What this computer already let Agents write, told as the general mirrors tell it. It gives no permission, and what
//! the old round would not write into a file never goes there because it went over.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::{Card, Gate, Ledger, Seen, Target};
use crate::State;
use crate::event::Whose;
use crate::linked::{on_disk, path_key, printed};
use crate::mirror::{Book, Due, Endings, Finish, Laid, Pause, Union, named};
use crate::model::DocId;

/// The link of the rules for every assistant. Each of them waits its first time on each computer.
pub(super) const FOR_ALL: &str = "all-rules";
/// Its folder is of whoever reads it, and that one changes as the assistants come and go.
pub(super) const SHARED: &str = "agents";

/// The mirrors that stand for what Agents does, and where each of their places is suggested. Whoever sets one of them
/// says it with these very words: said another way, it is another mirror and the person is asked again.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Links {
    pub places: BTreeMap<String, String>,
    pub mirrors: BTreeMap<String, Union>,
}

pub fn links() -> Links {
    serde_json::from_str(include_str!("links.json")).unwrap_or_default()
}

/// A place as the old round has it on this computer, and the assistant that is turned off with it.
#[derive(Debug, Clone, Copy)]
pub struct Room<'a> {
    pub place: &'a str,
    pub root: &'a Path,
    pub assistant: &'a str,
}

/// All the old round goes by.
pub struct Old<'a> {
    /// In whose name the mirrors are set.
    pub whose: &'a Whose,
    pub ledger: &'a Ledger,
    pub gate: &'a Gate,
    /// Only those the round goes to: one that waits for the line that names it is left out.
    pub targets: &'a [Target],
    pub rooms: &'a [Room<'a>],
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Known {
    at: PathBuf,
    doc: String,
    from: String,
    print: String,
    finish: Finish,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Carried {
    known: Vec<Known>,
    /// What the person stopped with a switch of Agents, which is also where they let it go on.
    pub(super) stopped: BTreeSet<Pause>,
    /// What may not go out as it is.
    pub(super) refused: BTreeSet<Pause>,
    /// What waits for an answer nobody gave yet.
    pub(super) unsaid: BTreeSet<Pause>,
    /// The document that a file is for, and those the person chose it over.
    chosen: Vec<(PathBuf, String, BTreeSet<String>)>,
    /// Each rule for every assistant, and whether the person let it out here.
    pub(super) for_all: Vec<(Pause, bool)>,
    /// What the person let in here of another computer, by the link and the document it goes on with.
    taken: BTreeSet<(String, String)>,
    /// Files Tisty wrote that no document of these mirrors goes to now. The person has not said what to do with them.
    pub behind: Vec<PathBuf>,
}

/// One due of these links, with the file as the old round spells it.
struct Goes<'a> {
    due: &'a Due,
    key: &'a str,
    file: &'a str,
    at: PathBuf,
    target: Option<&'a Target>,
    /// Another document goes to the same file.
    two: bool,
}

/// Nothing where the person did not say yes on this very computer.
pub fn carried(old: &Old<'_>, state: &State, laid: &Laid) -> Option<Carried> {
    if !old.ledger.consented() {
        return None;
    }
    let links = links();
    let goes = going(old, &links, state, laid);
    let mut all = Carried {
        stopped: turned_off(old.ledger, old.rooms, old.whose),
        behind: behind(old, &links, state, laid, &goes),
        for_all: for_all(old, state),
        taken: taken(old, &links, state, &goes),
        ..Carried::default()
    };
    for one in &goes {
        all.known.extend(known(old, one));
        let holds = one.target.and_then(holder) == Some(one.file);
        if holds && one.two {
            let thing = one.due.thing();
            let over = rivals(old, one, &goes);
            all.chosen.push((thing.at, thing.doc.to_owned(), over));
        }
        if !holds || !one.target.is_some_and(|at| old.ledger.syncs(&at.assistant)) {
            all.pause(old, one, holds);
        }
    }
    all.pause_unseen(old, &links, state, &goes);
    Some(all)
}

fn going<'a>(old: &Old<'a>, links: &'a Links, state: &'a State, laid: &'a Laid) -> Vec<Goes<'a>> {
    let ours: BTreeMap<String, &str> = (links.mirrors.keys())
        .map(|key| (named(old.whose, key), key.as_str()))
        .collect();
    let mut many: BTreeMap<String, usize> = BTreeMap::new();
    for one in &laid.due {
        *many.entry(path_key(&one.thing().at)).or_default() += 1;
    }
    laid.due
        .iter()
        .filter_map(|due| {
            let thing = due.thing();
            // The place may be spelled another way than the old round has it, so only what is inside it is the same.
            let at = match (
                room(old.rooms, &due.place),
                thing.at.strip_prefix(thing.root),
            ) {
                (Some(room), Ok(inside)) => room.root.join(inside),
                _ => thing.at.clone(),
            };
            let targets = old.targets;
            Some(Goes {
                due,
                key: ours.get(&due.mirror)?,
                file: &state.docs.get(&due.id.doc()?)?.file,
                target: targets.iter().find(|one| super::same_file(&one.at, &at)),
                at,
                two: many.get(&path_key(&thing.at)).is_some_and(|many| *many > 1),
            })
        })
        .collect()
}

pub(super) fn room<'a>(rooms: &'a [Room<'a>], place: &str) -> Option<&'a Room<'a>> {
    rooms.iter().find(|one| one.place == place)
}

// Also those that go nowhere today: let out here once, they do not ask again when they are back.
fn for_all(old: &Old<'_>, state: &State) -> Vec<(Pause, bool)> {
    let mirror = named(old.whose, FOR_ALL);
    let ours = super::holding(state);
    (state.docs.values())
        .filter(|one| ours(one))
        .map(|one| {
            let of = Pause {
                mirror: mirror.clone(),
                doc: Some(one.id.to_string()),
                place: None,
            };
            (of, old.ledger.rule_taken(&one.file))
        })
        .collect()
}

// A document that goes nowhere today is told to every link: nobody knows yet which will take it.
fn taken(
    old: &Old<'_>,
    links: &Links,
    state: &State,
    goes: &[Goes<'_>],
) -> BTreeSet<(String, String)> {
    let mut by: BTreeMap<DocId, BTreeSet<&str>> = BTreeMap::new();
    for (id, key) in goes
        .iter()
        .filter_map(|one| Some((one.due.id.doc()?, one.key)))
    {
        by.entry(id).or_default().insert(key);
    }
    let every: BTreeSet<&str> = links.mirrors.keys().map(String::as_str).collect();
    let ours = super::holding(state);
    (state.docs.values())
        .filter(|one| ours(one) && old.ledger.took(&one.file))
        .flat_map(|one| {
            let keys = by.get(&one.id).unwrap_or(&every).clone();
            // A rule for all asks its own yes, told apart.
            (keys.into_iter())
                .filter(|key| *key != FOR_ALL)
                .map(|key| (named(old.whose, key), one.id.to_string()))
        })
        .collect()
}

impl Carried {
    // What waits by itself on the new side is not paused: once the person answers there, it goes on as it did here.
    fn pause(&mut self, old: &Old<'_>, one: &Goes<'_>, holds: bool) {
        let thing = one.due.thing();
        let pause = |place: Option<&str>| Pause {
            mirror: one.due.mirror.clone(),
            doc: Some(thing.doc.to_owned()),
            place: place.map(str::to_owned),
        };
        if old.ledger.left(one.file) {
            self.declined(old, one.file).insert(pause(None));
            return;
        }
        if awaits(old.ledger, one.file) {
            self.unsaid.insert(pause(None));
            return;
        }
        let waits = old.gate.seen(one.file) == Some(Seen::WaitingHere);
        if one.key == FOR_ALL && waits && !old.ledger.rule_taken(one.file) {
            // Its first time waits by itself. One already written was let in and then taken back.
            if known(old, one).is_some() {
                self.stopped.insert(pause(None));
            }
            return;
        }
        let place = one.due.place.as_str();
        let let_in = (old.gate.admitted().iter()).any(|piece| piece.file() == one.file);
        match let_in {
            true if holds => {
                let off = one
                    .target
                    .is_some_and(|at| old.ledger.is_off(&at.assistant));
                if off && !is_off(old, one.key, place) {
                    self.stopped.insert(pause(Some(place)));
                }
            }
            true if !one.two => {
                self.unsaid.insert(pause(Some(place)));
            }
            false if !(thing.others || thing.elsewhere) => {
                self.refused.insert(pause(None));
            }
            _ => {}
        }
    }

    // With a header this Tisty cannot read whole, it may not go out even if the person says so in Agents.
    fn declined(&mut self, old: &Old<'_>, file: &str) -> &mut BTreeSet<Pause> {
        match old.gate.seen(file) == Some(Seen::Plain) {
            true => &mut self.refused,
            false => &mut self.stopped,
        }
    }

    // In the cloud, archived or for an assistant that is not here yet, a document goes nowhere today and may tomorrow.
    fn pause_unseen(&mut self, old: &Old<'_>, links: &Links, state: &State, goes: &[Goes<'_>]) {
        let seen: BTreeSet<_> = goes.iter().filter_map(|one| one.due.id.doc()).collect();
        let pause = |key: &str, doc: String| Pause {
            mirror: named(old.whose, key),
            doc: Some(doc),
            place: None,
        };
        let ours = super::holding(state);
        for kept in (state.docs.values()).filter(|one| !seen.contains(&one.id) && ours(one)) {
            let into = match (old.ledger.left(&kept.file), awaits(old.ledger, &kept.file)) {
                (true, _) => self.declined(old, &kept.file),
                (false, true) => &mut self.unsaid,
                (false, false) => continue,
            };
            into.extend((links.mirrors.keys()).map(|key| pause(key, kept.id.to_string())));
        }
    }

    /// Leaves only what is of these places, by their folder. What is stopped in every place is so only for the links that
    /// get their yes now: for the others it was already said, and the person may have resumed it.
    pub(super) fn only(&mut self, places: &BTreeMap<&str, &Path>, links: &BTreeSet<String>) {
        let there = |at: &Path| places.values().any(|root| at.starts_with(root));
        self.known.retain(|one| there(&one.at));
        self.chosen.retain(|(at, _, _)| there(at));
        let is_new = |one: &Pause| match &one.place {
            Some(place) => places.contains_key(place.as_str()),
            None => links.contains(&one.mirror),
        };
        self.stopped.retain(is_new);
        self.refused.retain(is_new);
        self.unsaid.retain(is_new);
        self.for_all.clear();
        self.taken.clear();
    }

    /// Nothing the new book knows is let go: the person may have been back in an earlier Tisty and come again.
    pub fn into(self, book: &mut Book) {
        let mut wrote_last = BTreeSet::new();
        for one in self.known {
            let newer = match book.row(&one.at) {
                None => true,
                Some(row) => row.file != one.print && holds(&one.at, &one.print),
            };
            if newer {
                book.known(&one.at, &one.doc, &one.from, &one.print, one.finish);
                wrote_last.insert(one.at);
            }
        }
        for one in self.stopped {
            book.pause_aside(one, true);
        }
        // Agents may not let these go on by itself: the person never said yes to them.
        for one in self.refused.into_iter().chain(self.unsaid) {
            book.pause(one, true);
        }
        let for_all = self.for_all.iter().filter(|(_, let_out)| *let_out);
        let for_all = for_all.map(|(one, _)| (&one.mirror, one.doc.as_deref().unwrap_or_default()));
        let taken = (self.taken.iter()).map(|(mirror, doc)| (mirror, doc.as_str()));
        for (mirror, doc) in for_all.chain(taken) {
            // What the person let out went with their yes.
            if !book.is_spent(mirror) {
                book.let_out(mirror, doc);
            }
        }
        for (at, doc, over) in self.chosen {
            // Whoever wrote the file last knows what the person chose last.
            if book.chosen(&at, []).is_none() || wrote_last.contains(&at) {
                book.choose(&at, &doc, over.iter().map(String::as_str));
            }
        }
    }
}

fn holds(at: &Path, print: &str) -> bool {
    matches!(on_disk(at), Ok(Some(now)) if printed(&now) == print)
}

/// The one document whose words the file is for, when nobody has to choose.
fn holder(target: &Target) -> Option<&str> {
    let [one] = target.pieces.as_slice() else {
        return None;
    };
    (!target.held() && !target.agents_own()).then(|| one.file())
}

fn known(old: &Old<'_>, one: &Goes<'_>) -> Option<Known> {
    // The old round reads the entry with the very text of its target.
    let at = one.target.map_or(one.at.as_path(), |target| &target.at);
    // Left with its agent, the file is not one Tisty wrote any more.
    if !old.ledger.applied_at(at).eq([one.file]) || old.ledger.stays(at) {
        return None;
    }
    let thing = one.due.thing();
    Some(Known {
        print: old.ledger.written(at)?.to_owned(),
        at: thing.at.clone(),
        doc: thing.doc.to_owned(),
        from: thing.from.to_owned(),
        finish: finish(&Card::of(thing.words)?, thing.plain),
    })
}

fn finish(card: &Card, plain: bool) -> Finish {
    Finish {
        endings: if plain { Endings::Lf } else { card.endings },
        bom: card.bom && !plain,
        open_end: card.open_end,
    }
}

// One that comes later, or waited that day, was not weighed in the choice, so the person is asked again.
fn rivals(old: &Old<'_>, one: &Goes<'_>, goes: &[Goes<'_>]) -> BTreeSet<String> {
    let at = path_key(&one.at);
    (goes.iter())
        .filter(|other| other.file != one.file && path_key(&other.at) == at)
        .filter(|other| old.gate.seen(other.file) == Some(Seen::Admitted))
        .map(|other| other.due.thing().doc.to_owned())
        .collect()
}

/// Nobody said «apply here» yet to one that needs it.
fn awaits(ledger: &Ledger, file: &str) -> bool {
    ledger.waits(file) && !ledger.took(file)
}

// The shared folder is written for whoever reads it, but what is of one assistant alone is turned off with that one. A place
// with no folder here, or a second one of the same assistant, goes by its name.
pub(super) fn assistant_of<'a>(
    rooms: &'a [Room<'a>],
    key: &str,
    place: &'a str,
) -> Option<&'a str> {
    let own = key.split('-').next().and_then(|level| room(rooms, level));
    (own.or_else(|| room(rooms, place)))
        .map(|of| of.assistant)
        .or_else(|| place.split('-').next())
}

/// What one switch of Agents stops: that of an assistant, or with none that of all of them. Turned back on, all that is in
/// the place goes on, so no document in it is named. The two are told apart: an assistant that was off by itself stays off
/// once all are back on. A link with no folder here is told too, for its folder may be away only for a while.
pub fn switch(rooms: &[Room<'_>], whose: &Whose, assistant: Option<&str>) -> BTreeSet<Pause> {
    let pause = |key: &str, place: Option<&str>| Pause {
        mirror: named(whose, key),
        doc: None,
        place: place.map(str::to_owned),
    };
    let links = links();
    let all = (links.mirrors.iter())
        .flat_map(|(key, link)| link.to.iter().map(move |to| (key, to.place.as_str())));
    match assistant {
        Some(one) => all
            .filter(|(key, place)| assistant_of(rooms, key, place) == Some(one))
            .map(|(key, place)| pause(key, Some(place)))
            .collect(),
        None => all.map(|(key, _)| pause(key, None)).collect(),
    }
}

fn is_off(old: &Old<'_>, key: &str, place: &str) -> bool {
    assistant_of(old.rooms, key, place).is_some_and(|one| old.ledger.is_off(one))
}

/// All that the switches now off stop.
pub(super) fn turned_off(ledger: &Ledger, rooms: &[Room<'_>], whose: &Whose) -> BTreeSet<Pause> {
    let each: BTreeSet<&str> = rooms.iter().map(|one| one.assistant).collect();
    let each = each.into_iter().filter(|one| ledger.is_off(one));
    let all = ledger.is_all_off().then_some(None);
    (each.map(Some).chain(all))
        .flat_map(|one| switch(rooms, whose, one))
        .collect()
}

fn behind(
    old: &Old<'_>,
    links: &Links,
    state: &State,
    laid: &Laid,
    goes: &[Goes<'_>],
) -> Vec<PathBuf> {
    let to: BTreeSet<String> = goes.iter().map(|one| path_key(&one.at)).collect();
    let untold: BTreeSet<&str> = (laid.held.iter())
        .filter_map(|one| Some(state.docs.get(&one.doc.as_ref()?.doc()?)?.file.as_str()))
        .collect();
    let untold_places = unlooked(old, links, state, laid);
    let looked = |at: &Path| {
        let mut rooms = old.rooms.iter();
        rooms.any(|one| !untold_places.contains(one.place) && at.starts_with(one.root))
    };
    old.ledger
        .written_files()
        .filter(|(at, files)| {
            let of_a_document = files.iter().any(|one| !super::builtin(one));
            let untold = files.iter().any(|one| untold.contains(one.as_str()));
            of_a_document && !untold && looked(at) && !to.contains(&path_key(at))
        })
        .map(|(at, _)| at.to_path_buf())
        .collect()
}

/// The places where some link could not say all that goes there: it is not set, waits for a yes or its folder is away.
fn unlooked<'a>(
    old: &Old<'_>,
    links: &'a Links,
    state: &State,
    laid: &'a Laid,
) -> BTreeSet<&'a str> {
    let mut all = BTreeSet::new();
    for (key, link) in &links.mirrors {
        let name = named(old.whose, key);
        let mut held = laid
            .held
            .iter()
            .filter(|one| one.mirror == name && one.doc.is_none());
        let set =
            (state.mirrors()).any(|one| one.name() == name && one.union.as_ref() == Some(link));
        if !set || held.clone().any(|one| one.place.is_none()) {
            all.extend(link.to.iter().map(|one| one.place.as_str()));
        }
        all.extend(held.by_ref().filter_map(|one| one.place.as_deref()));
    }
    all
}

#[cfg(test)]
#[path = "carried_test.rs"]
pub(super) mod tests;
