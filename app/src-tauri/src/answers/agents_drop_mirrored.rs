//! The same question and the same answer once the mirrors of Agents are what keeps the files.

use std::collections::BTreeSet;

use tisty_core::api::syncing::agents::Ledger;
use tisty_core::api::syncing::mirror::Stood;
use tisty_core::event::Whose;
use tisty_core::model::DocId;
use tisty_plugin::record::Installed;

use super::{Answered, Dropped, NotTaken, Reach, going, ids_of, named};
use crate::plugin_next::mirror::leaving::{self, Leaving};
use crate::plugin_next::mirror::list::Looked;
use crate::plugin_next::mirror::undoing::Looks;
use crate::plugins::kept::synced::whose;
use crate::wiring::agents::{self as places, Homes};
use crate::{Answer, Refusal, Session};

const AGENTS: &str = "agents";

/// What to look at, or nothing while the older book is still what writes here.
pub struct Mirrored {
    looked: Looked,
    /// Agents as the person has it now. Off or gone, its mirrors stand still and no file is taken away.
    record: Option<Installed>,
    docs: BTreeSet<DocId>,
}

impl Mirrored {
    pub fn of(session: &Session, ledger: &Ledger, files: &BTreeSet<String>) -> Option<Self> {
        if !ledger.went_over() {
            return None;
        }
        let looked = Looked::now(session);
        let ours = Whose {
            plugin: AGENTS.to_owned(),
            loose: false,
        };
        let record = looked.wanted().into_iter().find(|one| whose(one) == ours);
        let docs = (session.state.docs.values())
            .filter(|one| files.contains(&one.file))
            .map(|one| one.id)
            .collect();
        Some(Self {
            looked,
            record,
            docs,
        })
    }

    pub fn of_ids(session: &Session, here: &str, ids: &[String]) -> Option<Self> {
        let ledger = Ledger::open(session.paths.data(), here);
        Self::of(session, &ledger, &going(session, &ids_of(ids)))
    }

    pub fn foreseen(&self, looks: Looks<'_>) -> Answer<Leaving> {
        let Some(record) = &self.record else {
            return Ok(Leaving::default());
        };
        leaving::foreseen(&self.looked, record, &self.docs, looks)
            .map_err(|_| Refusal::of("unwritable"))
    }

    pub fn gone(
        &self,
        leaving: &Leaving,
        shown: &dyn Fn(&Stood) -> bool,
        looks: Looks<'_>,
    ) -> Answer<Vec<Stood>> {
        match &self.record {
            Some(record) => leaving::gone(&self.looked, record, leaving, shown, looks),
            None => Ok(Vec::new()),
        }
    }

    /// Those of its documents that are still in Tisty.
    pub fn still_in(&self, session: &Session) -> BTreeSet<DocId> {
        let there = |one: &&DocId| session.state.docs.contains_key(one);
        self.docs.iter().filter(there).copied().collect()
    }

    pub fn back(&self) -> Answer<()> {
        match &self.record {
            Some(record) => leaving::back(&self.looked, record, &self.docs),
            None => Ok(()),
        }
    }
}

fn read_by<'a>(homes: &Homes, all: impl Iterator<Item = &'a str>) -> Vec<String> {
    named(
        &all.flat_map(|place| places::readers_in(homes, place))
            .collect(),
    )
}

pub fn reach(homes: &Homes, leaving: &Leaving) -> Reach {
    let at: BTreeSet<String> = (leaving.goes())
        .map(|(one, _)| one.at.to_string_lossy().into_owned())
        .collect();
    let places = |(_, place)| place;
    Reach {
        at: at.into_iter().collect(),
        agents: read_by(homes, leaving.goes().map(places)),
        changed: read_by(homes, leaving.changed().map(places)),
        paused: read_by(homes, leaving.paused.iter().map(String::as_str)),
        rewritten: Vec::new(),
    }
}

/// Only what the question showed goes, once the documents are gone.
pub fn taken(
    kept: &Mirrored,
    (leaving, stays): (Leaving, &BTreeSet<DocId>),
    answer: &Answered,
    done: &mut Dropped,
    looks: Looks<'_>,
) {
    if !answer.away || done.gone.is_empty() {
        return;
    }
    let leaving = leaving.but(stays).for_good();
    let shown = |one: &Stood| answer.at.contains(&one.at.to_string_lossy().into_owned());
    let not_taken = |at: String, refusal: Refusal| NotTaken { at, refusal };
    match kept.gone(&leaving, &shown, looks) {
        Ok(stayed) => done
            .untaken
            .extend((stayed.iter().filter(|one| shown(one))).map(|one| {
                not_taken(
                    one.at.to_string_lossy().into_owned(),
                    Refusal::of("agentHeld"),
                )
            })),
        Err(why) => done.untaken.extend(
            answer
                .at
                .iter()
                .map(|at| not_taken(at.clone(), why.clone())),
        ),
    }
}
