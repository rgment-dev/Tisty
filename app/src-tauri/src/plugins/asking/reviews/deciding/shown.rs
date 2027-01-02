//! What waits, as the window shows it.
use std::collections::BTreeMap;

use serde::Serialize;
use tisty_core::api::documents::awaiting::{self, Landing, NotLanded, Shelf};
use tisty_core::api::documents::docs::{self};
use tisty_core::api::documents::merge::{Pick, lines::Hand};
use tisty_core::api::mcp::agent::veils_in;
use ulid::Ulid;

use super::super::assistants_run;
use super::landing::{
    Proposer, gone, is_new, made_already, may_land, named_here, not_landed, site,
};
use crate::answers::agent_changes::veiled_text;
use crate::plugins::asking::LetsIn;
use crate::plugins::kept::compared::{Looked, looked, piece_covered, plain};
use crate::plugins::kept::who::provenance_name;
use crate::{Answer, Refusal, Session};

/// A place where both sides wrote something else.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Torn {
    was: String,
    mine: String,
    theirs: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stands {
    /// Nobody touched it since, or it is something new.
    Takes,
    /// Somebody wrote there since, and both fit.
    Joins,
    /// Both wrote in the same lines: the person picks.
    Torn,
    /// It says so already.
    There,
    /// What it would change is gone.
    Lost,
}

/// What a yes would leave, for the window to show whole: it hands back `text` and `over` with the yes.
#[derive(Debug, PartialEq, Serialize)]
pub struct Leaves {
    pub(super) text: String,
    pub(super) over: Option<String>,
    uneven: bool,
    pub(super) looked: Looked,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewShown {
    review: String,
    /// The name of the plugin it comes from, or its id when that very one is not here.
    pub(super) by: String,
    /// Which one that is and who answers for it, while it is here.
    pub(super) from: Option<Origin>,
    /// What the document is called now, or what the new one would be.
    title: String,
    /// The folder something new would go in.
    pub(super) folder: Option<String>,
    pub(super) new: bool,
    why: Option<String>,
    at: String,
    print: String,
    pub(super) stands: Stands,
    pub(super) torn: Vec<Torn>,
    pub(super) leaves: Option<Leaves>,
    /// Why it can only be left.
    pub(super) shut: Option<Refusal>,
    /// A line that carries a secret is covered in what is shown.
    pub(super) veiled: bool,
    /// It is a script an agent can run on this computer.
    pub(super) runs: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(super) struct Origin {
    pub(super) id: String,
    pub(super) provenance: &'static str,
}

pub(crate) fn shown<'a>(
    now: &Session,
    (lets_in, by): (LetsIn, impl Into<Proposer<'a>>),
    id: Ulid,
    picks: &[Pick],
    bared: bool,
) -> Answer<ReviewShown> {
    let proposal = Shelf::of(&now.paths).read(id).ok_or_else(gone)?;
    let by = by.into().of(&proposal.card);
    let site = site(now, &proposal)?;
    let new = is_new(&proposal);
    let landing = awaiting::landing(&proposal, site.now.as_deref());
    let (stands, torn) = match &landing {
        _ if new && made_already(now, id) => (Stands::There, Vec::new()),
        Landing::There => (Stands::There, Vec::new()),
        Landing::Lost => (Stands::Lost, Vec::new()),
        Landing::Takes(_) => (Stands::Takes, Vec::new()),
        Landing::Joins(_) => (Stands::Joins, Vec::new()),
        Landing::Torn(pieces) => {
            let torn = pieces.iter().filter(|one| one.hand == Hand::Torn);
            (Stands::Torn, torn.collect())
        }
    };
    let mut veils = BTreeMap::new();
    if !bared && !torn.is_empty() {
        let whole = [
            proposal.base.as_deref(),
            site.now.as_deref(),
            Some(proposal.text.as_str()),
        ];
        veils.extend(
            whole
                .into_iter()
                .flatten()
                .flat_map(|one| veils_in(&plain(one))),
        );
    }
    let mut veiled = false;
    let mut seen = |piece: &str| {
        let plain = plain(piece);
        if bared {
            return plain;
        }
        let covered = piece_covered(&plain, &veils);
        veiled |= covered != plain;
        covered
    };
    let torn = torn
        .into_iter()
        .map(|one| Torn {
            was: seen(one.was),
            mine: seen(one.mine),
            theirs: seen(one.theirs),
        })
        .collect();
    let title = match site.kept {
        Some(kept) => kept.title.clone().unwrap_or_default(),
        None => proposal.card.title.clone(),
    };
    let lands = match matches!(stands, Stands::There | Stands::Lost) {
        true => None,
        false => match awaiting::lands(&proposal, site.now.as_deref(), picks) {
            Ok(lands) => Some(lands),
            Err(NotLanded::Unpicked) => None,
            Err(why) => return Err(not_landed(why)),
        },
    };
    let will = lands
        .as_ref()
        .map_or(proposal.text.as_str(), |one| &one.text);
    let shut = match stands {
        Stands::There | Stands::Lost => None,
        _ => may_land(now, (lets_in, by), &proposal, &site, will).err(),
    };
    let runs = assistants_run(will);
    let leaves = lands.map(|lands| {
        let looked = looked(site.now.as_deref().unwrap_or_default(), &lands.text, bared);
        veiled |= looked.veiled();
        Leaves {
            text: docs::print_of_text(&lands.text),
            over: lands.over,
            uneven: lands.uneven,
            looked,
        }
    });
    let folder = site.folder.and_then(|at| now.state.folders.get(&at));
    Ok(ReviewShown {
        review: awaiting::Name::Proposed(id).to_string(),
        by: named_here(by.record(), &proposal.card.by),
        from: by.record().map(|record| Origin {
            id: record.id.clone(),
            provenance: provenance_name(record.provenance),
        }),
        title: veiled_text(&title),
        folder: folder.map(|one| one.name.clone()),
        new,
        why: proposal.card.why.clone(),
        at: proposal.card.at.to_string(),
        print: proposal.card.print.clone(),
        stands,
        torn,
        leaves,
        shut,
        veiled,
        runs,
    })
}
