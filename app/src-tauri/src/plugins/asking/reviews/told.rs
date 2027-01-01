//! What waits that a plugin may be told of.

use tisty_core::api::documents::awaiting::{self, By, Name, Shelf, Waits};
use tisty_core::api::syncing::agents;
use tisty_core::event::{DocAdd, Event, Said as Told, Thing as Kept};
use tisty_core::model::{FolderId, Kept as Paper};
use tisty_core::{Op, State};
use tisty_plugin::bridge::{Kind as Types, Target, holds, reaches};
use tisty_plugin::calls::Refused;
use tisty_plugin::manifest::Root;
use tisty_plugin::record::Installed;

use super::{DOCS, OF_ITS_OWN, READ, called};
use crate::Session;
use crate::plugin_next::{doc_within, reached, read_through};
use crate::plugins::kept::found::folders_up;
use crate::plugins::kept::synced::whose;
use crate::plugins::kept::waiting_prints::print_with_key;

/// Where something waits: in a document, or in the folder something new would go to.
#[derive(Clone, Copy)]
pub(crate) enum Place<'a> {
    In(&'a Paper),
    Into(Option<FolderId>),
}

pub(crate) fn place_of<'a>(now: &'a Session, one: &Waits) -> Option<Place<'a>> {
    match (&one.of, &one.name) {
        (Some(Kept::Doc(id) | Kept::Entry(id, _)), _) => now.state.docs.get(id).map(Place::In),
        (Some(Kept::Folder(id)), _) => Some(Place::Into(Some(*id))),
        // What an agent drafts is made in the folder of agents, wherever that is.
        (None, Name::AgentDraft(_)) => {
            agents::root_of(&now.state).map(|root| Place::Into(Some(root)))
        }
        (None, _) => Some(Place::Into(None)),
        (Some(Kept::Task(_) | Kept::Unknown(_)), _) => None,
    }
}

/// The one judge of what a plugin is told of: out of its folder, or of what it could not read by itself, nothing is there.
pub(crate) fn within(
    now: &Session,
    record: &Installed,
    permission: &str,
    place: Place<'_>,
) -> bool {
    match place {
        Place::In(kept) => reached(now, record, kept, permission),
        Place::Into(folder) => {
            let into = |one: &str| folder_reached(now, record, one, folder);
            into(permission) && (!holds(record, DOCS) || into(DOCS))
        }
    }
}

/// Whether it may be told of what waits, which takes what reading it takes, or would take once it was made.
fn told_of(now: &Session, record: &Installed, one: &Waits, place: Place<'_>) -> bool {
    let would = match place {
        Place::In(_) => true,
        Place::Into(folder) => would_read(now, record, one, folder),
    };
    would && told_there(now, record, place)
}

pub(crate) fn told_there(now: &Session, record: &Installed, place: Place<'_>) -> bool {
    match place {
        Place::In(kept) => read_through(now, record, kept, READ),
        Place::Into(folder) => {
            let into = |one: &str| folder_reached(now, record, one, folder);
            into(READ) && into(DOCS)
        }
    }
}

/// A type the person keeps from a plugin is kept from it before there is a document too.
fn would_read(now: &Session, record: &Installed, one: &Waits, folder: Option<FolderId>) -> bool {
    let Name::Proposed(id) = one.name else {
        return true;
    };
    let proposal = Shelf::of(&now.paths).read(id);
    proposal.is_some_and(|one| reads_once_made(now, record, (id, folder), &one.text))
}

pub(crate) fn reads_once_made(
    now: &Session,
    record: &Installed,
    (id, folder): (ulid::Ulid, Option<FolderId>),
    text: &str,
) -> bool {
    would_be(now, id, folder, text).is_some_and(|made| read_through(now, record, &made, READ))
}

pub(crate) fn would_be(
    now: &Session,
    id: ulid::Ulid,
    folder: Option<FolderId>,
    text: &str,
) -> Option<Paper> {
    let d = DocAdd {
        file: id.to_string(),
        order: id.to_string(),
        said: Some(Told::of(text)),
        folder,
        ..DocAdd::default()
    };
    let by = now.config.device_id.clone();
    let mut then = State::default();
    then.apply(&Event::new(
        by,
        jiff::Timestamp::now(),
        Op::DocAdd { id, d },
    ));
    let made = then.docs.remove(&id)?;
    Some(Paper { folder, ..made })
}

/// Whether it may follow there what it proposed itself, with no reading of what is there.
pub(crate) fn follows(now: &Session, record: &Installed, place: Place<'_>) -> bool {
    OF_ITS_OWN.iter().any(|permission| match place {
        Place::In(kept) => doc_within(&now.state, record, kept, permission),
        Place::Into(folder) => folder_reached(now, record, permission, folder),
    })
}

pub(crate) fn may_read(now: &Session, record: &Installed, kept: &Paper) -> bool {
    OF_ITS_OWN
        .iter()
        .any(|permission| read_through(now, record, kept, permission))
}

/// What a plugin is told its words by. That of a clash comes made.
pub(crate) fn told_print(now: &Session, one: &Waits) -> Result<String, Refused> {
    match one.name {
        Name::Other(_) => Ok(one.print.clone()),
        _ => print_with_key(&now.paths, &one.name, &one.print),
    }
}

/// What a plugin is shown of what waits. What it proposed itself says only its own words to who may not read the rest.
pub(crate) fn shown(now: &Session, record: &Installed, one: &Waits) -> bool {
    if let Name::Called(id) = one.name {
        let call = Shelf::of(&now.paths).call(id);
        return call.is_some_and(|call| called::shown(now, record, &call));
    }
    place_of(now, one).is_some_and(|place| match (&one.name, place) {
        // Whose it is and whether it may know of it was judged by its mirrors already.
        (Name::Other(_), Place::In(_)) => follows(now, record, place),
        (Name::Other(_), Place::Into(_)) => true,
        _ => told_of(now, record, one, place) || is_own(record, one) && follows(now, record, place),
    })
}

pub(crate) fn is_own(record: &Installed, one: &Waits) -> bool {
    matches!(&one.by, By::Plugin(by) if *by == whose(record))
}

pub(crate) fn folder_reached(
    now: &Session,
    record: &Installed,
    permission: &str,
    folder: Option<FolderId>,
) -> bool {
    let state = &now.state;
    let folders = folders_up(state, folder);
    let there = folder.is_none_or(|at| state.folders.contains_key(&at));
    let target = Target::Doc {
        folders: &folders,
        root: folder
            .filter(|at| agents::holds_folder(state, *at))
            .map(|_| Root::Agents),
        held_back: folder.is_some_and(|at| state.folder_away(at)),
        kind: Types::DOC,
    };
    there && reaches(record, permission, target)
}

pub(crate) fn with_agents(now: &Session, proposed: Vec<awaiting::Card>) -> Vec<Waits> {
    let of_agents = awaiting::of_agents(&now.state, &now.config.device_id);
    let proposed = proposed.into_iter().map(Waits::from);
    proposed.chain(of_agents).collect()
}
