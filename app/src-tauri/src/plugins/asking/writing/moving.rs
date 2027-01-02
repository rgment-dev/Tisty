use std::collections::{BTreeMap, BTreeSet};

use tisty_core::api::syncing::agents;
use tisty_core::event::Filed;
use tisty_core::model::{DocId, FolderId, Kept};
use tisty_core::{Op, State};
use tisty_plugin::calls::filing::DocsMove;
use tisty_plugin::calls::{Change, Fault, Id, Refused};

use super::{refused, shown_first};
use crate::answers::agents_draft::Drafts;
use crate::plugins::Pass;
use crate::plugins::kept::found::doc_named;
use crate::{Session, doc_out, folder_open};

const OPENS: &str = "docs.organize";

/// Where a call says they go: that folder or none, or nothing when it says neither.
pub(crate) fn folder_told(folder: Change<Id>) -> Option<Option<FolderId>> {
    match folder {
        Change::Keep => None,
        Change::Clear => Some(None),
        Change::Set(at) => Some(Some(at.0)),
    }
}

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
fn within(state: &State, pass: &Pass, at: Option<FolderId>) -> bool {
    at.is_none_or(|at| state.folders.contains_key(&at)) && pass.reaches_as_any(state, at, OPENS)
}

/// The same of a folder of assistants, which only a permission given over that very place reaches.
fn within_agents(state: &State, pass: &Pass, at: FolderId) -> bool {
    agents::holds_folder(state, at) && pass.reaches_into(state, Some(at), OPENS)
}

/// Whether a plugin may put something in it: never in one of an assistant's, nor in one put away.
pub(crate) fn takes(now: &Session, pass: &Pass, at: Option<FolderId>) -> Result<(), Fault> {
    if !within(&now.state, pass, at) {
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

fn movable<'a>(now: &'a Session, pass: &Pass, id: &str, shown: bool) -> Result<&'a Kept, Fault> {
    let state = &now.state;
    let kept = doc_named(state, id)
        .filter(|kept| pass.doc_within(state, kept, OPENS))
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
    state: &State,
    pass: &Pass,
    docs: &[&Kept],
    into: Option<FolderId>,
) -> Result<(), Fault> {
    let Some(at) = into.filter(|at| agents::holds_folder(state, *at)) else {
        return takes(now, pass, into);
    };
    if !within_agents(state, pass, at) {
        return Err(Refused::Missing.into());
    }
    let root = now.paths.docs();
    let own = docs.iter().copied().all(agents::owning(&root, state));
    let elsewhere = agents::computer_of(state, into).is_some_and(|one| one != *now.store.device());
    if !own || elsewhere || agents::roots(state).contains(&at) {
        return Err(Refused::Unfit.into());
    }
    folder_open(state, at, true).map_err(refused)
}

/// With `shown`, those of assistants go too: the person is to read what it does before it is done.
pub(crate) fn routed(
    now: &Session,
    pass: &Pass,
    asked: DocsMove,
    shown: bool,
) -> Result<Route, Fault> {
    let ids: Vec<_> = asked.ids.into_iter().collect();
    let mut docs: Vec<&Kept> = Vec::with_capacity(ids.len());
    for id in &ids {
        let kept = movable(now, pass, id.as_str(), shown)?;
        if docs.iter().any(|one| one.id == kept.id) {
            return Err(Fault::invalid("ids"));
        }
        docs.push(kept);
    }
    if docs.is_empty() {
        return Err(Fault::invalid("ids"));
    }
    let into = folder_told(asked.folder);
    if let Some(into) = into {
        goes_in(now, &now.state, pass, &docs, into)?;
    }
    let before = asked.before.0.as_ref();
    let before = before
        .map(|id| movable(now, pass, id.as_str(), shown))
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
    let all = carried(now, &now.state, pass, &docs, &ops, shown, |kept| Kept {
        folder: into.unwrap_or(kept.folder),
        archived: asked.archived.0.unwrap_or(kept.archived),
        ..kept.clone()
    })?;
    let files = docs.iter().map(|one| one.file.clone()).collect();
    let titles = docs.iter().map(|one| one.title.clone().unwrap_or_default());
    let titles = titles.collect();
    Ok(Route {
        files,
        titles,
        ops,
        all,
        into,
        archived: asked.archived.0,
    })
}

/// Every one that goes, as it would stand. Its other languages go with it, so they have to be in reach as well.
fn carried(
    now: &Session,
    state: &State,
    pass: &Pass,
    docs: &[&Kept],
    ops: &[Op],
    shown: bool,
    then: impl Fn(&Kept) -> Kept,
) -> Result<BTreeSet<DocId>, Fault> {
    let mut all: BTreeSet<DocId> = docs.iter().map(|one| one.id).collect();
    let going = |op: &Op| match op {
        Op::DocMove { id, d } => d.folder.is_some().then_some(*id),
        Op::DocArchive { id } | Op::DocUnarchive { id } => Some(*id),
        _ => None,
    };
    for id in ops.iter().filter_map(going).collect::<BTreeSet<_>>() {
        let kept = now.state.docs.get(&id).ok_or(Refused::Missing)?;
        if all.insert(id) {
            movable(now, pass, &kept.file, shown)?;
        }
        if pass.gains(state, kept, &then(kept)) {
            return Err(Refused::Unfit.into());
        }
    }
    crate::answers::placing::may_carry(now, ops).map_err(|_| Refused::Unfit)?;
    Ok(all)
}

/// What puts each of them in its own folder, all or none, once `made` has made those that are not there yet. With
/// `shown`, those of assistants go too: the person is to read what it does before it is done.
pub(crate) fn sorted(
    now: &Session,
    pass: &Pass,
    goes: &[(&str, Option<FolderId>)],
    made: Vec<Op>,
    shown: bool,
) -> Result<Vec<Op>, Fault> {
    if goes.is_empty() {
        return Ok(Vec::new());
    }
    let mut groups: BTreeMap<Option<FolderId>, Vec<&Kept>> = BTreeMap::new();
    for (id, into) in goes {
        let kept = movable(now, pass, id, shown)?;
        crate::answers::placing::may_land(now, kept.id, *into).map_err(|_| Refused::Unfit)?;
        groups.entry(*into).or_default().push(kept);
    }
    // One folder after another, each as the ones before it leave them.
    let mut drafts = Drafts::over(now).told(made.clone());
    let mut ops = made;
    for (into, docs) in &groups {
        goes_in(now, drafts.state(), pass, docs, *into)?;
        let put = planned(drafts.state(), docs, Some(*into), None, None);
        drafts = drafts.told(put.clone());
        ops.extend(put);
    }
    let lands = |id: DocId| drafts.state().docs.get(&id).and_then(|one| one.folder);
    // Two languages of one document go together, so they cannot be told apart.
    let mut each = groups.iter();
    if each.any(|(into, docs)| docs.iter().any(|one| lands(one.id) != *into)) {
        return Err(Refused::Unfit.into());
    }
    let docs: Vec<&Kept> = groups.into_values().flatten().collect();
    carried(now, drafts.state(), pass, &docs, &ops, shown, |kept| Kept {
        folder: lands(kept.id),
        ..kept.clone()
    })?;
    Ok(ops)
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
