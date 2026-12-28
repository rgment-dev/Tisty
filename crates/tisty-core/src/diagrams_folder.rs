//! The folder Tisty once made for the diagrams made in none. Nothing is written about it: each computer reads from the
//! log that it was Tisty's and nobody's since, so what another one did offline is never undone.

use jiff::SignedDuration;
use serde::{Deserialize, Serialize};

use crate::event::{DeviceId, Event, FolderAdd, Look, Op};
use crate::model::{Folder, FolderId};
use crate::state::State;

const NAMES: [&str; 3] = ["Diagrams", "Diagramas", "Diagrammes"];
const ICON: &str = "shapes";
const HUE: &str = "purple";
/// It was only ever made for a diagram, which came right after it.
const RIGHT_AFTER: SignedDuration = SignedDuration::from_secs(5);

/// How much of a folder is Tisty's doing, while nobody has made it their own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Made {
    /// Born with that name and look; the diagram it was made for has not been read yet.
    Perhaps { by: DeviceId, at: jiff::Timestamp },
    /// Tisty's whole: it shows no look of its own, and nothing at all while it is empty.
    Whole,
    /// Of the person, with a look that Tisty alone gave it.
    Dressed,
}

pub(crate) fn born(event: &Event, d: &FolderAdd) -> Option<Made> {
    let ours = by_window(event)
        && event.batch.is_none()
        && d.parent.is_none()
        && NAMES.contains(&d.name.as_str())
        && d.icon.as_deref() == Some(ICON)
        && d.color.as_deref() == Some(HUE);
    ours.then(|| Made::Perhaps {
        by: event.device.clone(),
        at: event.timestamp,
    })
}

fn by_window(event: &Event) -> bool {
    !event.undo && !event.redo && event.via.is_none()
}

/// Read before the event is applied. Answers whether it is the pass that once dressed these folders, which changes nothing now.
pub(crate) fn heard(state: &mut State, event: &Event) -> bool {
    match &event.op {
        Op::DocAdd { d, .. } => {
            if let Some(folder) = d.folder.and_then(|id| state.folders.get_mut(&id)) {
                filled(folder, event);
            }
        }
        Op::FolderLook { id, d } => {
            if let Some(folder) = state.folders.get_mut(id) {
                if dressing(folder, event, d) {
                    folder.made = Some(Made::Dressed);
                    return true;
                }
                handed_over(folder);
            }
        }
        op => {
            if let Some(folder) = touched(op).and_then(|id| state.folders.get_mut(&id)) {
                handed_over(folder);
            }
        }
    }
    false
}

fn filled(folder: &mut Folder, event: &Event) {
    let Some(Made::Perhaps { by, at }) = &folder.made else {
        return;
    };
    let since = event.timestamp.duration_since(*at);
    if *by == event.device && !since.is_negative() && since <= RIGHT_AFTER {
        folder.made = Some(Made::Whole);
        (folder.icon, folder.color) = (None, None);
    }
}

// Whoever chooses a look does it one folder at a time; only the pass that dressed them all came in a batch,
// and each computer made its own.
fn dressing(folder: &Folder, event: &Event, d: &Look) -> bool {
    by_window(event)
        && event.batch.is_some()
        && matches!(folder.made, None | Some(Made::Dressed))
        && folder.parent.is_none()
        && folder.icon.is_none()
        && folder.color.is_none()
        && NAMES.contains(&folder.name.as_str())
        && d.icon == Some(Some(ICON.into()))
        && d.color == Some(Some(HUE.into()))
}

/// The folder an event makes the person's: moving the others around it does not.
fn touched(op: &Op) -> Option<FolderId> {
    match op {
        Op::FolderMove { id, d } => d.folder.is_some().then_some(*id),
        Op::FolderRename { id, .. }
        | Op::FolderLook { id, .. }
        | Op::FolderArchive { id }
        | Op::FolderUnarchive { id }
        | Op::FolderGuard { id, .. } => Some(*id),
        _ => None,
    }
}

// Whoever took it as it stood, look and all, keeps it so.
fn handed_over(folder: &mut Folder) {
    if matches!(folder.made.take(), Some(Made::Whole | Made::Dressed)) {
        folder.icon = Some(ICON.into());
        folder.color = Some(HUE.into());
    }
}

impl State {
    /// Whether a folder is on the shelves: the one Tisty made for the diagrams only while it holds anything.
    pub fn shows_folder(&self, id: FolderId) -> bool {
        self.folders
            .get(&id)
            .is_some_and(|one| one.made != Some(Made::Whole) || self.holds_any(id))
    }

    // What was put away or thrown out comes back to its folder, so it counts as held by it.
    fn holds_any(&self, id: FolderId) -> bool {
        self.docs.values().any(|one| one.folder == Some(id))
            || self.trash.values().any(|one| one.kept.folder == Some(id))
            || self.folders.values().any(|one| one.parent == Some(id))
    }

    /// The same steps, saying first that a folder seen here with no look has none: to an older version it still wears Tisty's.
    pub fn as_seen_here(&self, ops: Vec<Op>) -> Vec<Op> {
        let bare = |op: &Op| {
            let whole =
                matches!(op, Op::FolderLook { d, .. } if d.icon.is_some() && d.color.is_some());
            let id = touched(op).filter(|_| !whole)?;
            let made = &self.folders.get(&id)?.made;
            matches!(made, Some(Made::Whole | Made::Dressed)).then(|| Op::FolderLook {
                id,
                d: Look {
                    icon: Some(None),
                    color: Some(None),
                },
            })
        };
        let mut said: Vec<Op> = ops.iter().filter_map(bare).collect();
        said.extend(ops);
        said
    }
}

#[cfg(test)]
#[path = "diagrams_folder_test.rs"]
mod tests;
