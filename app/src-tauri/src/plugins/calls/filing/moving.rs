use std::collections::BTreeMap;
use std::sync::Mutex;

use serde_json::Value;
use tisty_core::model::{DocId, FolderId, Kept};
use tisty_core::{Op, State};
use tisty_plugin::calls::filing::DocsMove;
use tisty_plugin::calls::things::{Outcome, Settled};
use tisty_plugin::calls::{Fault, Refused, read};
use tisty_plugin::record::Installed;

use super::answer::docs_told;
use crate::plugin_next::Asked;
use crate::plugins::asking::writing::moving::{Route, filed, routed};
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::undo::{Did, Done, offer};
use crate::to_window::wrote_beyond;
use crate::{Answer, Refusal, Session, held};

/// Where a document stands, and whether it is put away.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stood {
    folder: Option<FolderId>,
    order: String,
    archived: bool,
}

impl Stood {
    fn of(kept: &Kept) -> Self {
        Self {
            folder: kept.folder,
            order: kept.order.clone(),
            archived: kept.archived,
        }
    }
}

/// Each document moved, as it stood and as it stands.
type Moved = Vec<(DocId, Stood, Stood)>;

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    use tauri::Manager;
    let session = asked.app.state::<Mutex<Session>>();
    let went: DocsMove = read(asked.args)?;
    let archived = went.archived.0 == Some(true);
    let (files, titles, moved) = moved(&session, asked.record, went, asked.stopped)?;
    if !moved.is_empty() {
        wrote_beyond(asked.app);
        let did = match archived {
            true => Did::DocArchived,
            false => Did::DocMoved,
        };
        let done = titles.iter().map(|title| Done::new(did, title)).collect();
        offer(asked.app, &asked.record.id, done, move |app| {
            undone(&app.state::<Mutex<Session>>(), &moved)?;
            wrote_beyond(app);
            Ok(())
        });
    }
    let said = Settled {
        answer: Outcome::Done,
        things: docs_told(files.into_iter())?,
        print: None,
        review: None,
    };
    Ok(tisty_plugin::calls::json(&said)?)
}

type Went = (Vec<String>, Vec<String>, Moved);

fn moved(
    session: &Mutex<Session>,
    record: &Installed,
    asked: DocsMove,
    stopped: &dyn Fn() -> bool,
) -> Result<Went, Fault> {
    caught_up(session)?;
    let mut now = held(session);
    let Route {
        files, titles, ops, ..
    } = routed(&now, record, asked, false)?;
    if stopped() {
        return Err(Refused::Cancelled.into());
    }
    let was = standing(&now.state, &ops);
    if !ops.is_empty() {
        now.as_plugin(&record.id, |now| now.commit_all(ops))
            .map_err(|_| Refused::Failed)?;
    }
    let moved = was.into_iter().filter_map(|(id, was)| {
        let is = Stood::of(now.state.docs.get(&id)?);
        (is != was).then_some((id, was, is))
    });
    let moved = moved.collect();
    Ok((files, titles, moved))
}

fn standing(state: &State, ops: &[Op]) -> BTreeMap<DocId, Stood> {
    let ids = ops.iter().filter_map(|op| match op {
        Op::DocMove { id, .. } | Op::DocArchive { id } | Op::DocUnarchive { id } => Some(*id),
        _ => None,
    });
    ids.filter_map(|id| Some((id, Stood::of(state.docs.get(&id)?))))
        .collect()
}

/// Every one goes back, or none when any of them was moved since.
fn undone(session: &Mutex<Session>, moved: &Moved) -> Answer<()> {
    let mut now = held(session);
    now.reload()?;
    let mut ops = Vec::new();
    for (id, was, is) in moved {
        let kept = now.state.docs.get(id);
        if kept.map(Stood::of).as_ref() != Some(is) {
            return Err(Refusal::of("undoChanged"));
        }
        if let Some(at) = was.folder
            && (!now.state.folders.contains_key(&at) || now.state.folder_away(at))
        {
            return Err(Refusal::of("undoChanged"));
        }
        if was.archived != is.archived {
            ops.push(match was.archived {
                true => Op::DocArchive { id: *id },
                false => Op::DocUnarchive { id: *id },
            });
        }
        if (was.folder, &was.order) != (is.folder, &is.order) {
            let folder = (was.folder != is.folder).then_some(was.folder);
            ops.push(filed(*id, folder, Some(was.order.clone())));
        }
    }
    now.commit_all(ops)?;
    Ok(())
}

#[cfg(test)]
#[path = "moving_test.rs"]
mod tests;
