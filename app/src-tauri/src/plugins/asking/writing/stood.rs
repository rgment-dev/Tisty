use std::collections::BTreeMap;

use tisty_core::Op;
use tisty_core::State;
use tisty_core::model::{DocId, FolderId, Kept};
use tisty_plugin::calls::Refused;

use super::moving::filed;
use crate::{Answer, Refusal, Session};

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
#[derive(Debug, Clone, Default)]
pub(crate) struct Moved(Vec<(DocId, Stood, Stood)>);

/// Does all of it in the name of the plugin, or nothing.
pub(crate) fn moved(now: &mut Session, plugin: &str, ops: Vec<Op>) -> Result<Moved, Refused> {
    if ops.is_empty() {
        return Ok(Moved::default());
    }
    let was = standing(&now.state, &ops);
    now.as_plugin(plugin, |now| now.commit_all(ops))
        .map_err(|_| Refused::Failed)?;
    let all = was.into_iter().filter_map(|(id, was)| {
        let is = Stood::of(now.state.docs.get(&id)?);
        (is != was).then_some((id, was, is))
    });
    Ok(Moved(all.collect()))
}

fn standing(state: &State, ops: &[Op]) -> BTreeMap<DocId, Stood> {
    let ids = ops.iter().filter_map(|op| match op {
        Op::DocMove { id, .. } | Op::DocArchive { id } | Op::DocUnarchive { id } => Some(*id),
        _ => None,
    });
    ids.filter_map(|id| Some((id, Stood::of(state.docs.get(&id)?))))
        .collect()
}

impl Moved {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn holds(&self, doc: DocId) -> bool {
        self.0.iter().any(|(id, ..)| *id == doc)
    }

    /// What takes every one back, or nothing when any of them was moved since.
    pub(crate) fn back(&self, state: &State) -> Answer<Vec<Op>> {
        let mut ops = Vec::new();
        for (id, was, is) in &self.0 {
            let kept = state.docs.get(id);
            if kept.map(Stood::of).as_ref() != Some(is) {
                return Err(Refusal::of("undoChanged"));
            }
            if let Some(at) = was.folder
                && (!state.folders.contains_key(&at) || state.folder_away(at))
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
        Ok(ops)
    }
}
