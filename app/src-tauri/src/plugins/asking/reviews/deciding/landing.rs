//! Whether a proposal may still be taken, and by what the person is told when it may not.

use tisty_core::api::documents::awaiting::{self, NotLanded, Proposal};
use tisty_core::api::documents::docs::{self, BODY_AT_MOST};
use tisty_core::api::syncing::agents;
use tisty_core::event::{Thing, Whose};
use tisty_core::model::{FolderId, Kept};
use tisty_core::witness::channel;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;
use ulid::Ulid;

use super::super::{PROPOSE, Place, fits_a_change, fits_something_new, judging, within};
use crate::plugins::Pass;
use crate::plugins::asking::LetsIn;
use crate::plugins::kept::synced::whose;
use crate::{Answer, Refusal, Session, blamed};

/// Who is here under the id of whoever proposed it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Proposer<'a> {
    On(&'a Installed),
    Off(&'a Installed),
    Gone,
}

impl<'a> From<Option<&'a Installed>> for Proposer<'a> {
    fn from(one: Option<&'a Installed>) -> Self {
        one.map_or(Self::Gone, Self::On)
    }
}

impl<'a> From<Option<&'a (Installed, bool)>> for Proposer<'a> {
    fn from(one: Option<&'a (Installed, bool)>) -> Self {
        match one {
            Some((record, true)) => Self::On(record),
            Some((record, false)) => Self::Off(record),
            None => Self::Gone,
        }
    }
}

impl<'a> Proposer<'a> {
    /// Another may be here by now under the same id, and it proposed nothing.
    pub(super) fn of(self, card: &awaiting::Card) -> Self {
        match self {
            Self::On(record) | Self::Off(record) if card.is_of(&whose(record)) => self,
            _ => Self::Gone,
        }
    }

    pub(super) fn record(self) -> Option<&'a Installed> {
        match self {
            Self::On(record) | Self::Off(record) => Some(record),
            Self::Gone => None,
        }
    }
}

/// Where a proposal lands and what is there now.
pub(super) struct Site<'a> {
    pub(super) kept: Option<&'a Kept>,
    pub(super) folder: Option<FolderId>,
    pub(super) now: Option<String>,
}

pub(super) fn site<'a>(now: &'a Session, proposal: &Proposal) -> Answer<Site<'a>> {
    let doc = match &proposal.card.of {
        Some(Thing::Doc(id)) => Some(id),
        _ => None,
    };
    let kept = doc
        .and_then(|id| now.state.docs.get(id))
        .filter(|kept| now.state.thing_stands(&Thing::Doc(kept.id)));
    let says = match kept {
        Some(kept) => Some(docs::read(&now.paths.docs(), &kept.file).map_err(|e| {
            blamed(
                channel::WINDOW,
                "what is proposed could not be read against its document",
                e,
            )
        })?),
        None => None,
    };
    let folder = match &proposal.card.of {
        Some(Thing::Folder(id)) => Some(*id),
        _ => None,
    };
    Ok(Site {
        kept,
        folder,
        now: says,
    })
}

pub(super) fn is_new(proposal: &Proposal) -> bool {
    proposal.base.is_none()
}

/// A new document takes the id of its proposal, so a yes said twice makes it once.
pub(super) fn made_already(now: &Session, id: Ulid) -> bool {
    now.state.docs.contains_key(&id)
}

/// Whether it may still be taken: whoever proposed it is still here, with the same reach, and it leaves what it should.
pub(super) fn may_land(
    now: &Session,
    (lets_in, by): (LetsIn, Proposer<'_>),
    proposal: &Proposal,
    site: &Site<'_>,
    will: &str,
) -> Answer<()> {
    let record = match by.of(&proposal.card) {
        Proposer::On(record) => record,
        Proposer::Off(_) => return Err(Refusal::of("reviewByOff")),
        Proposer::Gone => return Err(Refusal::of("reviewByNobody")),
    };
    if will.len() as u64 > BODY_AT_MOST {
        return Err(Refusal::of("documentTooLong"));
    }
    let unreached = || Refusal::of("reviewOutOfReach");
    let fits = |pass: &Pass, place: Place<'_>, fits: Result<(), Fault>| match within(
        now, pass, PROPOSE, place,
    ) {
        true => fits.map_err(refusal),
        false => Err(unreached()),
    };
    let (Some(kept), Some(was)) = (site.kept, site.now.as_deref()) else {
        let folder = site.folder;
        if folder.is_some_and(|at| !now.state.folders.contains_key(&at)) {
            return Err(Refusal::of("noSuchFolder"));
        }
        let pass = judging(lets_in, record).ok_or_else(unreached)?;
        return fits(
            &pass,
            Place::Into(folder),
            fits_something_new(now, pass.id(), folder, will),
        );
    };
    let pass = judging(lets_in, record).ok_or_else(unreached)?;
    fits(
        &pass,
        Place::In(kept),
        fits_a_change(now, &pass, kept, (was, will)),
    )?;
    // Words of an assistant nobody approved yet would be taken in with these, unread.
    let unread = agents::owns(&now.paths.docs(), &now.state, kept)
        && agents::Card::of(was).is_some()
        && kept.agreed.as_deref() != Some(docs::print_of_text(was).as_str());
    match unread {
        true => Err(Refusal::of("agentProposalOverUnagreed")),
        false => Ok(()),
    }
}

pub(super) fn not_landed(why: NotLanded) -> Refusal {
    Refusal::of(match why {
        NotLanded::There => "reviewThere",
        NotLanded::Lost => "noSuchDoc",
        NotLanded::Settled => "reviewGone",
        NotLanded::Unpicked => "cannotWeave",
        NotLanded::Changed => "reviewChanged",
    })
}

pub(crate) fn gone() -> Refusal {
    Refusal::of("reviewGone")
}

pub(crate) fn refusal(fault: Fault) -> Refusal {
    let otherwise = match fault.why {
        Refused::Locked => "documentLocked",
        Refused::Missing => "noSuchDoc",
        _ => "reviewUnfit",
    };
    match fault.reason {
        Some(why) => Refusal {
            name: why.name,
            ..Refusal::of(why.code)
        },
        None => Refusal::of(otherwise),
    }
}

/// Another may be here by now under the same id, and it proposed nothing.
pub(crate) fn named_here(record: Option<&Installed>, by: &Whose) -> String {
    let same = record.filter(|record| whose(record) == *by);
    same.map_or_else(|| by.plugin.clone(), |record| record.name.clone())
}
