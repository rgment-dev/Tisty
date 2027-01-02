//! The files that go with documents the person deletes or takes out in a window of Tisty, where a mirror keeps them. It
//! says what would go before they answer, and takes away nothing they were not shown.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use tisty_core::api::syncing::linked::same_file;
use tisty_core::api::syncing::mirror::{
    Act, Book, Halted, LetsGo, Pause, Row, Stood, Why, foresee_let_go, unsigned,
};
use tisty_core::model::DocId;
use tisty_plugin::calls::Refused;

use crate::answers::agents_chosen::as_led;
use crate::plugins::asking::mirrors::undoing::{self, GOES, Looks};
use crate::plugins::kept::mirrors::Mirrored;
use crate::plugins::kept::mirrors::here::{Ground, named};
use crate::plugins::kept::mirrors::list::Looked;
use crate::{Answer, Refusal};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Leaving {
    /// What stops, and whether it still goes there.
    parts: Vec<(Pause, bool)>,
    roots: BTreeMap<String, PathBuf>,
    /// Those that go, and those that stay with the reason, each with its place.
    pub files: Vec<(Stood, String)>,
    /// The places paused whole where some of them has a file, which stays.
    pub paused: BTreeSet<String>,
}

impl Leaving {
    pub fn goes(&self) -> impl Iterator<Item = (&Stood, &str)> {
        self.told(Act::Leave)
    }

    /// Those somebody changed since Tisty wrote them.
    pub fn changed(&self) -> impl Iterator<Item = (&Stood, &str)> {
        self.told(Act::Wait(Why::Behind))
    }

    /// Without those documents, which stay in Tisty after all.
    pub fn but(mut self, kept: &BTreeSet<DocId>) -> Self {
        let kept: BTreeSet<String> = kept.iter().map(ToString::to_string).collect();
        self.parts
            .retain(|(one, _)| one.doc.as_ref().is_none_or(|doc| !kept.contains(doc)));
        self.files.retain(|(one, _)| !kept.contains(&one.doc));
        self
    }

    /// Only what keeps that file.
    pub fn of_file(mut self, at: &Path) -> Self {
        self.files
            .retain(|(one, _)| same_file(&as_led(&one.at), at));
        let its = |part: &Pause| {
            let mut all = self.files.iter();
            all.any(|(one, place)| {
                part.doc.as_ref() == Some(&one.doc) && part.place.as_ref() == Some(place)
            })
        };
        self.parts.retain(|(part, _)| its(part));
        self
    }

    /// Of documents that are no more: nothing writes them again, and one that comes back goes there as before.
    pub fn for_good(mut self) -> Self {
        for (_, still) in &mut self.parts {
            *still = false;
        }
        self
    }

    fn of(&self, part: &Pause) -> impl Iterator<Item = &Stood> {
        let its = self.goes().filter(|(one, place)| {
            part.doc.as_ref() == Some(&one.doc) && part.place.as_deref() == Some(*place)
        });
        its.map(|(one, _)| one)
    }

    fn told(&self, act: Act) -> impl Iterator<Item = (&Stood, &str)> {
        let all = self.files.iter().filter(move |(one, _)| one.act == act);
        all.map(|(one, place)| (one, place.as_str()))
    }
}

pub fn foreseen(
    looked: &Looked,
    plugin: &dyn Mirrored,
    docs: &BTreeSet<DocId>,
    looks: Looks<'_>,
) -> Result<Leaving, Refused> {
    let (state, by, book) = (&looked.state, plugin.whose(), looked.book()?);
    let others = looked.others(plugin.id());
    undoing::over(looks, |on| {
        let ground = Ground::asked_by(on, &looked.paths, (plugin, &others), named(state));
        let laid = ground.laid(state, &looked.here, &book);
        let mut told = Leaving::default();
        for set in state.mirrors().filter(|one| *one.whose == by) {
            let (name, to) = (set.name(), set.union.map(|one| one.to).unwrap_or_default());
            let places: BTreeSet<String> = to.into_iter().map(|one| one.place).collect();
            told.roots
                .extend(undoing::roots(&ground, &by, &name, &places));
            for (place, doc) in places
                .iter()
                .flat_map(|place| docs.iter().map(move |doc| (place, doc)))
            {
                let (said, from) = (doc.to_string(), format!("{name}/{place}"));
                let still = laid
                    .due
                    .iter()
                    .any(|one| one.mirror == name && one.id == *doc && one.place == *place);
                let wrote =
                    (book.rows()).any(|row| !row.only_in() && row.from == from && row.doc == said);
                // No document has an empty name, so only a pause of the whole place answers to one.
                if book.paused(&name, "", place) {
                    if wrote {
                        told.paused.insert(place.clone());
                    }
                    continue;
                }
                if still || wrote {
                    let part = Pause {
                        mirror: name.clone(),
                        doc: Some(said),
                        place: Some(place.clone()),
                    };
                    told.parts.push((part, still));
                }
            }
        }
        let parts: Vec<Pause> = told.parts.iter().map(|(one, _)| one.clone()).collect();
        let lets = |row: &Row| ground.stands(state, &row.from, &row.at, GOES);
        let places: BTreeMap<undoing::One, String> = (book.rows())
            .filter_map(|row| Some((undoing::of_row(row), unsigned(&row.from)?.2.to_owned())))
            .collect();
        let all = foresee_let_go(&looked.home(), &book, &parts, &told.roots, &lets);
        let place_of = |one: &Stood| places.get(&undoing::of_stood(one)).cloned();
        told.files = (all.into_iter())
            .map(|one| {
                // The book has yet to know one whose write was cut.
                let cut = || undoing::place_in(&told.roots, &one.at).map(str::to_owned);
                let place = place_of(&one).or_else(cut).unwrap_or_default();
                (one, place)
            })
            .collect();
        told
    })
}

/// Takes away those of them the person was shown, and stops each document where it still goes. Gives back what stayed.
pub fn gone(
    looked: &Looked,
    plugin: &dyn Mirrored,
    leaving: &Leaving,
    shown: &dyn Fn(&Stood) -> bool,
    looks: Looks<'_>,
) -> Answer<Vec<Stood>> {
    let unwritable = || Refusal::of("unwritable");
    let machine = looked.machine().ok_or_else(unwritable)?;
    let (home, by, others) = (looked.home(), plugin.whose(), looked.others(plugin.id()));
    let goes: BTreeSet<_> = leaving
        .goes()
        .filter(|(one, _)| shown(one))
        .map(|(one, _)| undoing::of_stood(one))
        .collect();
    let told = undoing::over(looks, |on| {
        let lets = |row: &Row| {
            if !goes.contains(&undoing::of_row(row)) {
                return Err(Why::Moving);
            }
            let (_, _, place) = unsigned(&row.from).ok_or(Why::Unread)?;
            let places = [(by.clone(), place.to_owned())].into();
            let ground = Ground::asked_by(on, &looked.paths, (plugin, &others), places);
            ground.stands(&looked.state, &row.from, &row.at, GOES)
        };
        each((&home, machine), leaving, &lets)
    });
    told.map_err(|_| unwritable())?
}

/// The documents went already and nobody could ask for these again, so one that cannot go stops no other.
fn each(here: (&Path, &str), leaving: &Leaving, lets: LetsGo<'_>) -> Answer<Vec<Stood>> {
    let mut stayed = Vec::new();
    for part in leaving.parts.chunks(1) {
        match undoing::patiently(here, part, &leaving.roots, lets, &|_| true) {
            Ok(told) => stayed.extend(told.into_iter().filter(|one| one.act != Act::Leave)),
            Err(Halted::Stopped(_)) => {
                stops(here, part)?;
                let its = part.iter().flat_map(|(one, _)| leaving.of(one));
                // Somebody changed it or it may not be taken any more: nothing says which.
                stayed.extend(its.cloned().map(|one| Stood {
                    act: Act::Wait(Why::Failed),
                    ..one
                }));
            }
            Err(why) => return Err(undoing::refused(why)),
        }
    }
    Ok(stayed)
}

/// Still taken out here, though its files stayed.
fn stops((home, machine): (&Path, &str), parts: &[(Pause, bool)]) -> Answer<()> {
    let done = Book::change(home, machine, |book| {
        for (one, _) in parts.iter().filter(|(_, still)| *still) {
            book.pause_aside(one.clone(), true);
        }
    });
    done.map_err(|_| Refusal::of("unwritable"))
}

/// Lets go on what was stopped when it was taken out here. What the person paused in Settings stays so.
pub fn back(looked: &Looked, plugin: &dyn Mirrored, docs: &BTreeSet<DocId>) -> Answer<()> {
    let unwritable = || Refusal::of("unwritable");
    let machine = looked.machine().ok_or_else(unwritable)?;
    let by = plugin.whose();
    let docs: BTreeSet<String> = docs.iter().map(ToString::to_string).collect();
    let names: Vec<String> = (looked.state.mirrors())
        .filter(|one| *one.whose == by)
        .map(|one| one.name())
        .collect();
    let done = Book::change(&looked.home(), machine, |book| {
        for name in &names {
            let its: Vec<Pause> = book
                .pauses_of(name)
                .filter(|(one, theirs)| {
                    !theirs && one.doc.as_ref().is_some_and(|doc| docs.contains(doc))
                })
                .map(|(one, _)| one.clone())
                .collect();
            for one in its {
                book.pause_aside(one, false);
            }
        }
    });
    done.map_err(|_| unwritable())
}

#[cfg(test)]
#[path = "leaving_test.rs"]
mod tests;
