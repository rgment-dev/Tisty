//! The same question and the same answer once the mirrors of Agents are what keeps the files.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tisty_core::api::syncing::agents::{Ledger, Target, path_key, same_file};
use tisty_core::api::syncing::mirror::{Act, Stood, Why};
use tisty_core::model::DocId;
use tisty_plugin::record::Installed;

use super::super::agents_chosen::{Said, as_led};
use super::super::agents_ledger;
use super::{
    Answered, Dropped, Loose, NotTaken, Reach, gated, going, ids_of, loose_in, named, root_of,
};
use crate::plugins::asking::mirrors::leaving::{self, Leaving};
use crate::plugins::asking::mirrors::undoing::{Looks, on_this_one};
use crate::plugins::door::mirrors::StandsNow;
use crate::plugins::kept::mirrors::list::Looked;
use crate::plugins::kept::synced::whose;
use crate::plugins::running::mirrors::staying;
use crate::wiring::agents::{self as places, Homes};
use crate::{Answer, Refusal, Session, held};

pub const LOOKS: Looks<'static> = &on_this_one;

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
        let ours = places::whose();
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

    /// The documents a mirror left that file for, gone from Tisty or not.
    fn of_file(session: &Session, ledger: &Ledger, at: &Path) -> Option<Self> {
        let mut kept = Self::of(session, ledger, &BTreeSet::new())?;
        let (book, at) = (kept.looked.book().ok()?, as_led(at));
        let its = (book.rows())
            .filter(|row| !row.only_in() && same_file(&as_led(&row.at), &at))
            .filter_map(|row| row.doc.parse().ok());
        kept.docs = its.collect();
        (!kept.docs.is_empty()).then_some(kept)
    }

    pub fn of_ids(session: &Session, here: &str, ids: &[String]) -> Option<Self> {
        let ledger = agents_ledger::open(&session.paths, here);
        Self::of(session, &ledger, &going(session, &ids_of(ids)))
    }

    pub fn foreseen(&self, looks: Looks<'_>) -> Answer<Leaving> {
        let Some(record) = &self.record else {
            return Ok(Leaving::default());
        };
        leaving::foreseen(&self.looked, &StandsNow::of(record), &self.docs, looks)
            .map_err(|_| Refusal::of("unwritable"))
    }

    pub fn gone(
        &self,
        leaving: &Leaving,
        shown: &dyn Fn(&Stood) -> bool,
        looks: Looks<'_>,
    ) -> Answer<Vec<Stood>> {
        match &self.record {
            Some(record) => {
                leaving::gone(&self.looked, &StandsNow::of(record), leaving, shown, looks)
            }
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
            Some(record) => leaving::back(&self.looked, &StandsNow::of(record), &self.docs),
            None => Ok(()),
        }
    }
}

/// The documents whose choice for this computer is another one now, and the one the person said it of though it is the
/// same: the mirrors may not have been told the last time.
#[derive(Default)]
pub struct Choice {
    pub out: Option<Mirrored>,
    pub back: Option<Mirrored>,
    over: Option<(Looked, Vec<Held>)>,
}

/// A file that more than one document may go to, and the one it is for.
type Held = (PathBuf, DocId);

impl Choice {
    pub fn between(
        session: &Session,
        homes: Option<&Homes>,
        (here, was): (&str, &Ledger),
        (asked, goes): Said<'_>,
    ) -> Self {
        let now = agents_ledger::open(&session.paths, here);
        if !now.went_over() {
            return Self::default();
        }
        let chosen = |out: bool| {
            let all = session.state.docs.values().map(|one| &one.file);
            let other = all.filter(|file| {
                let said = *file == asked && goes != out;
                now.left(file) == out && (said || was.left(file) != out)
            });
            let docs: BTreeSet<String> = other.cloned().collect();
            (!docs.is_empty())
                .then(|| Mirrored::of(session, &now, &docs))
                .flatten()
        };
        let over = homes.map_or_else(Vec::new, |homes| held_by(session, homes, &now, asked));
        Self {
            out: chosen(true),
            back: chosen(false),
            over: (!over.is_empty()).then(|| (Looked::now(session), over)),
        }
    }

    /// Says to the mirrors which document each file is for, before any of them may go on.
    pub fn told_over(&self) -> Answer<()> {
        match &self.over {
            Some((looked, all)) => staying::document_over(looked, &places::whose(), all),
            None => Ok(()),
        }
    }

    /// Chosen where nobody was shown a file, so those of a document taken out stay until the person answers for them.
    pub fn followed(self) -> Answer<()> {
        self.told_over()?;
        if let Some(kept) = &self.back {
            kept.back()?;
        }
        if let Some(kept) = &self.out {
            kept.gone(&kept.foreseen(LOOKS)?, &|_| false, LOOKS)?;
        }
        Ok(())
    }
}

/// Where that document could go and the person chose between it and another.
fn held_by(session: &Session, homes: &Homes, now: &Ledger, asked: &str) -> Vec<Held> {
    let gate = gated(session, now);
    let its = places::sides(homes, &gate, asked).places;
    let chosen: BTreeSet<String> = (its.into_iter().map(|(place, _)| place))
        .filter(|place| now.chosen(place).is_some())
        .collect();
    if chosen.is_empty() {
        return Vec::new();
    }
    let id_of = |file: &str| {
        let mut all = session.state.docs.values();
        all.find(|one| one.file == file).map(|one| one.id)
    };
    let all = places::targets(homes, &gate, now);
    (all.into_iter())
        .filter_map(|one| {
            let [piece] = one.target.pieces.as_slice() else {
                return None;
            };
            let place = path_key(places::folder_of(piece.card(), &one.target.at));
            let id = id_of(piece.file()).filter(|_| chosen.contains(&place))?;
            Some((one.target.at, id))
        })
        .collect()
}

/// That file, which nobody places now, once the mirror that kept it took it away. None where no mirror did.
pub fn loose_gone(
    session: &Mutex<Session>,
    homes: &Homes,
    here: &str,
    at: &str,
) -> Answer<Option<Target>> {
    let kept = {
        let now = held(session);
        let ledger = agents_ledger::open(&now.paths, here);
        let mut loose = loose_now(&now, homes, &ledger).into_iter();
        loose.find(|(one, _)| one.at == at).and_then(|(_, target)| {
            let kept = Mirrored::of_file(&now, &ledger, &target.at)?;
            Some((kept, target))
        })
    };
    let Some((kept, target)) = kept else {
        return Ok(None);
    };
    let at = as_led(Path::new(at));
    let leaving = kept.foreseen(LOOKS)?.of_file(&at).for_good();
    let its = |one: &Stood| same_file(&as_led(&one.at), &at);
    let stayed = kept.gone(&leaving, &its, LOOKS)?;
    match at.exists() {
        true => {
            let mut before = leaving.changed().map(|(one, _)| one);
            let why = before.find(|one| its(one));
            let why = why.or_else(|| stayed.iter().find(|one| its(one)));
            Err(why_stays(why.map(|one| one.act)))
        }
        false => Ok(Some(target)),
    }
}

/// Only one somebody changed is said to have changed.
pub fn why_stays(act: Option<Act>) -> Refusal {
    Refusal::of(match act {
        Some(Act::Wait(Why::Behind)) => "agentFileStays",
        _ => "agentFileNotDeleted",
    })
}

fn loose_now(session: &Session, homes: &Homes, ledger: &Ledger) -> Vec<(Loose, Target)> {
    let gate = gated(session, ledger);
    let placed = places::targets(homes, &gate, ledger);
    let rooted = root_of(&session.state).is_some();
    loose_in(homes, &gate, ledger, &placed, rooted)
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
                    why_stays(Some(one.act)),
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
