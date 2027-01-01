use std::collections::BTreeSet;

use tisty_core::api::syncing::agents;
use tisty_core::event::Filed;
use tisty_core::model::{DocId, FolderId, Kept};
use tisty_core::{Op, State};
use tisty_plugin::bridge::{Kind, Target, reaches};
use tisty_plugin::calls::filing::DocsMove;
use tisty_plugin::calls::{Change, Fault, Refused};
use tisty_plugin::manifest::Root;
use tisty_plugin::record::Installed;

use super::{refused, shown_first};
use crate::plugins::door::reach::doc_within;
use crate::plugins::kept::found::{doc_named, folders_up};
use crate::{Session, doc_out, folder_open};

const OPENS: &str = "docs.organize";

/// What a call would move, worked out before any of it does.
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    pub files: Vec<String>,
    pub titles: Vec<String>,
    pub ops: Vec<Op>,
    /// Every one that goes, those that only make room for them aside.
    pub all: BTreeSet<DocId>,
    pub into: Option<Option<FolderId>>,
    pub archived: Option<bool>,
}

/// Whether a document that stood in that folder, or in none, would be in its reach.
pub(crate) fn within(state: &tisty_core::State, record: &Installed, at: Option<FolderId>) -> bool {
    let folders = folders_up(state, at);
    let target = Target::Doc {
        folders: &folders,
        root: None,
        held_back: false,
        kind: Kind::DOC,
    };
    at.is_none_or(|at| state.folders.contains_key(&at)) && reaches(record, OPENS, target)
}

/// The same of a folder of assistants, which only a permission given over that very place reaches.
pub(crate) fn within_agents(state: &tisty_core::State, record: &Installed, at: FolderId) -> bool {
    let folders = folders_up(state, Some(at));
    let target = Target::Doc {
        folders: &folders,
        root: Some(Root::Agents),
        held_back: false,
        kind: Kind::DOC,
    };
    agents::holds_folder(state, at) && reaches(record, OPENS, target)
}

/// Whether a plugin may put something in it: never in one of an assistant's, nor in one put away.
pub(crate) fn takes(now: &Session, record: &Installed, at: Option<FolderId>) -> Result<(), Fault> {
    if !within(&now.state, record, at) {
        return Err(Refused::Missing.into());
    }
    let Some(at) = at else {
        return Ok(());
    };
    if agents::holds_folder(&now.state, at) {
        return Err(Refused::Unfit.into());
    }
    folder_open(&now.state, at, true).map_err(refused)
}

fn movable<'a>(
    now: &'a Session,
    record: &Installed,
    id: &str,
    shown: bool,
) -> Result<&'a Kept, Fault> {
    let state = &now.state;
    let kept = doc_named(state, id)
        .filter(|kept| doc_within(state, record, kept, OPENS))
        .ok_or(Refused::Missing)?;
    if kept.page_of.is_some() || state.of_a_task(kept).is_some() {
        return Err(Refused::Unfit.into());
    }
    if state.shut(kept.id) {
        return Err(Refused::Locked.into());
    }
    doc_out(state, kept.id).map_err(refused)?;
    match !shown && agents::owns(&now.paths.docs(), state, kept) {
        true => Err(shown_first()),
        false => Ok(kept),
    }
}

/// Whether they go into a folder of assistants: only what is theirs already does, and not to the computer of another.
fn goes_in(
    now: &Session,
    record: &Installed,
    docs: &[&Kept],
    into: Option<FolderId>,
) -> Result<(), Fault> {
    let state = &now.state;
    let Some(at) = into.filter(|at| agents::holds_folder(state, *at)) else {
        return takes(now, record, into);
    };
    if !within_agents(state, record, at) {
        return Err(Refused::Missing.into());
    }
    let own = agents::owning(&now.paths.docs(), state)(docs[0]);
    let elsewhere = agents::computer_of(state, into).is_some_and(|one| one != *now.store.device());
    if !own || elsewhere || agents::roots(state).contains(&at) {
        return Err(Refused::Unfit.into());
    }
    folder_open(state, at, true).map_err(refused)
}

/// Whether standing there would put it within a permission that does not reach it where it stands: no plugin gives
/// itself what the person kept from it.
fn opened(state: &State, record: &Installed, is: &Kept, then: &Kept) -> bool {
    let reached = |kept: &Kept, permission: &str| doc_within(state, record, kept, permission);
    record
        .granted
        .iter()
        .any(|one| reached(then, &one.id) && !reached(is, &one.id))
}

/// With `shown`, those of assistants go too: the person is to read what it does before it is done.
pub(crate) fn routed(
    now: &Session,
    record: &Installed,
    asked: DocsMove,
    shown: bool,
) -> Result<Route, Fault> {
    let ids: Vec<_> = asked.ids.into_iter().collect();
    let mut docs: Vec<&Kept> = Vec::with_capacity(ids.len());
    for id in &ids {
        let kept = movable(now, record, id.as_str(), shown)?;
        if docs.iter().any(|one| one.id == kept.id) {
            return Err(Fault::invalid("ids"));
        }
        docs.push(kept);
    }
    if docs.is_empty() {
        return Err(Fault::invalid("ids"));
    }
    let into = match asked.folder {
        Change::Keep => None,
        Change::Clear => Some(None),
        Change::Set(at) => Some(Some(at.0)),
    };
    if let Some(into) = into {
        goes_in(now, record, &docs, into)?;
    }
    let before = asked.before.0.as_ref();
    let before = before
        .map(|id| movable(now, record, id.as_str(), shown))
        .transpose()?;
    let lands = |kept: &Kept| into.unwrap_or(kept.folder);
    if let Some(at) = before
        && docs
            .iter()
            .any(|one| one.id == at.id || lands(one) != at.folder || now.state.held_away(at))
    {
        return Err(Fault::invalid("before"));
    }
    for one in &docs {
        crate::answers::placing::may_land(now, one.id, lands(one)).map_err(|_| Refused::Unfit)?;
        if asked.archived.0 == Some(true) {
            crate::answers::placing::may_go(now, one.id).map_err(|_| Refused::Unfit)?;
        }
    }
    let ops = planned(
        &now.state,
        &docs,
        into,
        before.map(|at| at.id),
        asked.archived.0,
    );
    // Its other languages go with it, so they have to be in reach as well.
    let mut named: BTreeSet<DocId> = docs.iter().map(|one| one.id).collect();
    let going = |op: &Op| match op {
        Op::DocMove { id, d } => d.folder.is_some().then_some(*id),
        Op::DocArchive { id } | Op::DocUnarchive { id } => Some(*id),
        _ => None,
    };
    let all: BTreeSet<DocId> = ops.iter().filter_map(going).collect();
    for id in &all {
        let kept = now.state.docs.get(id).ok_or(Refused::Missing)?;
        if !named.contains(id) {
            movable(now, record, &kept.file, shown)?;
        }
        let mut then = kept.clone();
        then.folder = into.unwrap_or(kept.folder);
        then.archived = asked.archived.0.unwrap_or(kept.archived);
        if opened(&now.state, record, kept, &then) {
            return Err(Refused::Unfit.into());
        }
    }
    crate::answers::placing::may_carry(now, &ops).map_err(|_| Refused::Unfit)?;
    let files = docs.iter().map(|one| one.file.clone()).collect();
    let titles = docs.iter().map(|one| one.title.clone().unwrap_or_default());
    let titles = titles.collect();
    named.extend(all);
    Ok(Route {
        files,
        titles,
        ops,
        all: named,
        into,
        archived: asked.archived.0,
    })
}

pub(crate) fn filed(id: DocId, folder: Option<Option<FolderId>>, order: Option<String>) -> Op {
    Op::DocMove {
        id,
        d: Filed {
            folder,
            page_of: None,
            order,
        },
    }
}

fn planned(
    state: &State,
    docs: &[&Kept],
    into: Option<Option<FolderId>>,
    before: Option<DocId>,
    archived: Option<bool>,
) -> Vec<Op> {
    let mut ops = Vec::new();
    // Told to stay where it stands, it keeps its place there too.
    let going: Vec<&&Kept> = docs
        .iter()
        .filter(|one| before.is_some() || into.is_some_and(|into| into != one.folder))
        .collect();
    if let Some(first) = going.first() {
        let folder = into.unwrap_or(first.folder);
        ops.extend(seated(state, &going, folder, before));
        for one in &going {
            ops.extend(crate::answers::tongues::following(state, one.id, folder));
        }
    }
    if let Some(away) = archived {
        let family = docs
            .iter()
            .flat_map(|one| crate::answers::tongues::with_kin(state, one.id));
        let stands = |id: &DocId| state.docs.get(id).is_some_and(|one| one.archived != away);
        ops.extend(family.filter(stands).map(|id| match away {
            true => Op::DocArchive { id },
            false => Op::DocUnarchive { id },
        }));
    }
    ops
}

fn seated(
    state: &State,
    going: &[&&Kept],
    folder: Option<FolderId>,
    before: Option<DocId>,
) -> Vec<Op> {
    let leaves = |id: DocId| going.iter().any(|one| one.id == id);
    let mut sitting: Vec<(DocId, String)> = state
        .docs
        .values()
        .filter(|one| one.page_of.is_none() && one.folder == folder)
        .filter(|one| !state.held_away(one) && !leaves(one.id))
        .map(|one| (one.id, one.order.clone()))
        .collect();
    sitting.sort_by(|(one, a), (other, b)| a.cmp(b).then(one.cmp(other)));
    let first = before.and_then(|at| sitting.iter().position(|(id, _)| *id == at));
    let mut dealt: BTreeSet<DocId> = BTreeSet::new();
    for (nth, one) in going.iter().enumerate() {
        let at = first.map(|first| first + nth);
        let keys: Vec<&str> = sitting.iter().map(|(_, order)| order.as_str()).collect();
        let (mine, fresh) = tisty_core::order::dealt(&keys, at);
        for ((id, order), fresh) in sitting.iter_mut().zip(fresh) {
            if let Some(fresh) = fresh {
                *order = fresh;
                dealt.insert(*id);
            }
        }
        let at = at.unwrap_or(sitting.len());
        sitting.insert(at, (one.id, mine));
    }
    let moved = |id: DocId| going.iter().find(|one| one.id == id);
    sitting
        .into_iter()
        .filter_map(|(id, order)| match moved(id) {
            Some(one) => {
                let folder = (one.folder != folder).then_some(folder);
                Some(filed(id, folder, Some(order)))
            }
            None => dealt.contains(&id).then(|| filed(id, None, Some(order))),
        })
        .collect()
}
