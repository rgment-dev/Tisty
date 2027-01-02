//! A round a plugin does not wait for. It does what the next one would do by itself, and only its own is told of it.

use std::collections::BTreeMap;
use std::sync::Mutex;

use tisty_core::api::syncing::mirror::{
    Act, Book, Foreseen, Laid, Of, Stood, Union, Why, foresee, named as mirror_of,
};
use tisty_plugin::calls::mirror::{MirrorDoes, MirrorRan, MirrorRun};
use tisty_plugin::calls::things::Outcome;
use tisty_plugin::calls::{Fault, Refused};

use crate::Session;
use crate::plugins::kept::mirrors::foreseen;
use crate::plugins::kept::mirrors::here::{Ground, named};
use crate::plugins::kept::mirrors::list::Looked;
use crate::plugins::kept::mirrors::{DOCS, Mirrored};
use crate::plugins::kept::placed::standing::{Here as Computer, on_this_computer};

/// All there was to do, right before it was done.
struct Before {
    looked: Looked,
    book: Book,
    laid: Laid,
    seen: Vec<Foreseen>,
}

pub fn run(
    session: &Mutex<Session>,
    plugin: &dyn Mirrored,
    asked: &MirrorRun,
    goes: &dyn Fn() -> Result<Vec<Stood>, Refused>,
) -> Result<MirrorRan, Fault> {
    let looked = Looked::of(session);
    // Its mirrors may have been set on another computer, where it talked with an agent.
    plugin
        .store()
        .heard(&looked.paths.private(), &looked.state)?;
    let only = names(&looked, plugin, asked)?;
    let before = on_this_computer(|on| Before::of(on, looked, plugin)).ok_or(Refused::Failed)??;
    let stood = goes()?;
    on_this_computer(|on| before.told(on, plugin, (asked, only), &stood))
        .ok_or(Refused::Failed.into())
}

/// The thing it names alone, once all it names is there.
fn names(looked: &Looked, plugin: &dyn Mirrored, asked: &MirrorRun) -> Result<Option<Of>, Fault> {
    let state = &looked.state;
    if let Some(key) = &asked.mirror.0 {
        let by = plugin.whose();
        let mut all = state.mirrors();
        if !all.any(|one| *one.whose == by && one.key == key.as_str()) {
            return Err(Refused::Missing.into());
        }
    }
    let seen = |kept: &_| plugin.knows_of(state, kept);
    let of = asked.of.0.as_ref();
    of.map(|of| crate::plugins::kept::mirrors::allowed::one_of(looked, plugin, of, &seen))
        .transpose()
}

impl Before {
    fn of(on: &Computer<'_>, looked: Looked, plugin: &dyn Mirrored) -> Result<Self, Refused> {
        let others = looked.others(plugin.id());
        let book = looked.book()?;
        let ground = Ground::asked_by(on, &looked.paths, (plugin, &others), named(&looked.state));
        let laid = ground.laid(&looked.state, &looked.here, &book);
        let things: Vec<_> = laid.due.iter().map(|one| one.thing()).collect();
        let seen = foresee(&looked.home(), &book, &things);
        drop((things, ground));
        Ok(Self {
            looked,
            book,
            laid,
            seen,
        })
    }

    fn told(
        mut self,
        on: &Computer<'_>,
        plugin: &dyn Mirrored,
        (asked, only): (&MirrorRun, Option<Of>),
        stood: &[Stood],
    ) -> MirrorRan {
        let reads = plugin.holds(DOCS);
        let by = plugin.whose();
        let asked = |key: &str| (asked.mirror.0.as_ref()).is_none_or(|one| one.as_str() == key);
        let all = self.looked.state.mirrors();
        let all: Vec<(String, Option<Union>)> = all
            .filter(|one| *one.whose == by && asked(one.key))
            .map(|one| (mirror_of(&by, one.key), one.union))
            .collect();
        // Which documents those take says what is in them, so to who may not read any it is only told that they wait.
        let hides =
            |one: &Union| !reads && crate::plugins::kept::mirrors::allowed::chosen_by_words(one);
        let hidden = all.iter().any(|(_, one)| one.as_ref().is_some_and(hides));
        let held = self.laid.held.iter().any(|one| {
            let its = one.doc.is_none() || only.is_none() || one.doc == only;
            its && !matches!(one.why, Why::Archived | Why::NotHere)
                && all.iter().any(|(name, _)| *name == one.mirror)
        });
        if let Some(id) = only {
            let doc = id.to_string();
            self.laid.due.retain(|one| one.id == id);
            self.laid.held.retain(|one| one.doc.as_ref() == Some(&id));
            self.seen.retain(|one| one.doc == doc);
        }
        for one in &mut self.seen {
            let done = stood
                .iter()
                .find(|done| (&done.doc, &done.at, &done.part) == (&one.doc, &one.at, &one.part));
            one.act = match (done, one.act) {
                (Some(done), _) => done.act,
                (None, Act::Rest) => Act::Rest,
                // The round left it as it was, for all of its mirror or its place stands still.
                (None, _) => Act::Wait(Why::Moving),
            };
        }
        let looked = &self.looked;
        let mine: BTreeMap<String, &Union> = (all.iter())
            .filter_map(|(name, one)| Some((name.clone(), one.as_ref()?)))
            .filter(|(_, one)| !hides(one))
            .collect();
        let others = looked.others(plugin.id());
        let ground = Ground::asked_by(on, &looked.paths, (plugin, &others), named(&looked.state));
        let (changes, more) = match reads {
            true => {
                let kept = (&self.book, &mine);
                foreseen::changes(looked, &ground, plugin, &self.laid, &self.seen, kept)
            }
            false => foreseen::unnamed(looked, &ground, plugin, &self.laid, &mine),
        };
        let changes: Vec<_> = changes.into_iter().map(|one| one.change).collect();
        let waits = hidden || held || changes.iter().any(|one| one.does == MirrorDoes::Wait);
        MirrorRan {
            answer: match waits {
                true => Outcome::Waiting,
                false => Outcome::Done,
            },
            changes,
            more,
        }
    }
}

#[cfg(test)]
#[path = "running_test.rs"]
mod tests;
