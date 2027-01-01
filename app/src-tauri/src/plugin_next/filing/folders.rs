use std::sync::Mutex;

use serde_json::{Value, json};
use tisty_core::Op;
use tisty_core::api::documents::places::Making;
use tisty_core::api::syncing::agents;
use tisty_core::event::FolderAdd;
use tisty_core::model::{FolderId, hue, icon};
use tisty_plugin::bridge::{Kind, Target, reaches};
use tisty_plugin::calls::filing::DocsCreateFolder;
use tisty_plugin::calls::things::{Outcome, Settled};
use tisty_plugin::calls::{Fault, Refused, read};
use tisty_plugin::manifest::Root;
use tisty_plugin::record::Installed;

use super::super::Asked;
use super::{OPENS, thing_of};
use crate::plugins::asking::writing::refused;
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::found::folders_up;
use crate::plugins::kept::undo::{Did, Done, offer};
use crate::to_window::wrote_beyond;
use crate::{Answer, Refusal, Session, folder_open, held};

#[derive(Debug, Clone)]
struct Made {
    id: FolderId,
    name: String,
    /// False when one like it was there already.
    new: bool,
}

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    use tauri::Manager;
    let session = asked.app.state::<Mutex<Session>>();
    let made = made(&session, asked.record, &read(asked.args)?, asked.stopped)?;
    if made.new {
        wrote_beyond(asked.app);
        let done = vec![Done::new(Did::FolderMade, &made.name)];
        let made = made.clone();
        offer(asked.app, &asked.record.id, done, move |app| {
            undone(&app.state::<Mutex<Session>>(), &made)?;
            wrote_beyond(app);
            Ok(())
        });
    }
    let said = Settled {
        answer: Outcome::Done,
        things: vec![thing_of(json!({ "folder": made.id.to_string() }))?],
        print: None,
        review: None,
    };
    Ok(tisty_plugin::calls::json(&said)?)
}

/// Whether a document that stood in that folder, or in none, would be in its reach.
pub fn within(state: &tisty_core::State, record: &Installed, at: Option<FolderId>) -> bool {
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
pub fn within_agents(state: &tisty_core::State, record: &Installed, at: FolderId) -> bool {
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
pub fn takes(now: &Session, record: &Installed, at: Option<FolderId>) -> Result<(), Fault> {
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

fn made(
    session: &Mutex<Session>,
    record: &Installed,
    asked: &DocsCreateFolder,
    stopped: &dyn Fn() -> bool,
) -> Result<Made, Fault> {
    let name = crate::answers::shelves::named_folder(asked.name.as_str())
        .map_err(|_| Fault::invalid("name"))?;
    let known = asked.icon.0.as_ref().map(|one| one.as_str());
    if known.is_some_and(|one| !icon::known(one)) {
        return Err(Fault::invalid("icon"));
    }
    let hue = match asked.hue.0.as_ref().map(|one| hue::kept(one.as_str())) {
        Some(None) => return Err(Fault::invalid("hue")),
        Some(Some(hue)) => Some(hue.to_owned()),
        None => None,
    };
    caught_up(session)?;
    let mut now = held(session);
    let parent = asked.folder.0.map(|at| at.0);
    takes(&now, record, parent)?;
    let there = now.state.under(parent);
    let agents_own = parent.is_none() && name == agents::FOLDER && known == Some(agents::ICON);
    if agents_own {
        return Err(Refused::Unfit.into());
    }
    if let Some(one) = there.iter().find(|one| one.name == name && !one.archived) {
        if agents::holds_folder(&now.state, one.id) {
            return Err(Refused::Unfit.into());
        }
        return Ok(Made {
            id: one.id,
            name,
            new: false,
        });
    }
    crate::answers::placing::may_make(&now, parent, None, Making::Folder)
        .map_err(|_| Refused::Unfit)?;
    if parent.is_some_and(|at| now.state.depth(Some(at)) >= tisty_core::model::DEEPEST) {
        return Err(Refused::Unfit.into());
    }
    if stopped() {
        return Err(Refused::Cancelled.into());
    }
    let order = tisty_core::order::last_of(there.iter().map(|one| one.order.as_str()));
    let id = ulid::Ulid::generate();
    let op = Op::FolderAdd {
        id,
        d: FolderAdd {
            name: name.clone(),
            order,
            parent,
            icon: known.map(str::to_owned),
            color: hue,
            computer: None,
        },
    };
    now.as_plugin(&record.id, |now| now.commit(op))
        .map_err(|_| Refused::Failed)?;
    Ok(Made {
        id,
        name,
        new: true,
    })
}

/// Only while it stands as it was made and nothing was put in it: what the person did with it is never thrown out.
fn undone(session: &Mutex<Session>, made: &Made) -> Answer<()> {
    let mut now = held(session);
    now.reload()?;
    let id = made.id;
    let holds = now.state.folders.values().any(|one| one.parent == Some(id))
        || now.state.docs.values().any(|one| one.folder == Some(id));
    let folder = now.state.folders.get(&id);
    if holds || folder.is_none_or(|one| one.name != made.name || one.archived) {
        return Err(Refusal::of("undoChanged"));
    }
    now.commit(Op::FolderDelete { id })?;
    Ok(())
}

#[cfg(test)]
#[path = "folders_test.rs"]
mod tests;
