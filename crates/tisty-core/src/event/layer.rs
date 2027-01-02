use std::collections::BTreeSet;
use std::path::PathBuf;

use super::{Event, Op};
use crate::model::{DocId, FolderId, ListId, TaskId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Layer {
    Tasks,
    Docs,
}

impl Layer {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Tasks => "tasks",
            Self::Docs => "docs",
        }
    }
}

impl Op {
    /// Exhaustive on purpose: a new operation does not build until it says which layer it writes.
    pub const fn layer(&self) -> Option<Layer> {
        match self {
            Op::TaskAdd { .. }
            | Op::TaskUpdate { .. }
            | Op::TaskDone { .. }
            | Op::TaskReopen { .. }
            | Op::TaskDrop { .. }
            | Op::TaskDelete { .. }
            | Op::TaskHide { .. }
            | Op::TaskShow { .. }
            | Op::TaskMove { .. }
            | Op::TaskDescribe { .. }
            | Op::TaskLog { .. }
            | Op::TaskLogEdit { .. }
            | Op::TaskResolve { .. }
            | Op::TaskUnresolve { .. }
            | Op::TaskReopenAsk { .. }
            | Op::TaskReopenUnask { .. }
            | Op::TaskOwner { .. }
            | Op::TaskOwnerAsk { .. }
            | Op::TaskOwnerUnask { .. }
            | Op::StepAdd { .. }
            | Op::StepDone { .. }
            | Op::StepUndone { .. }
            | Op::StepSaid { .. }
            | Op::StepUnsaid { .. }
            | Op::StepText { .. }
            | Op::StepRemove { .. }
            | Op::TaskPaged { .. }
            | Op::StepReorder { .. }
            | Op::StepDrop { .. }
            | Op::StepUndrop { .. }
            | Op::TaskRecord { .. }
            | Op::RecordStage { .. }
            | Op::TaskMark { .. }
            | Op::TaskRef { .. }
            | Op::ListAdd { .. }
            | Op::ListRename { .. }
            | Op::ListLook { .. }
            | Op::ListArchive { .. }
            | Op::ListUnarchive { .. }
            | Op::ListDelete { .. } => Some(Layer::Tasks),
            Op::FolderAdd { .. }
            | Op::FolderRename { .. }
            | Op::FolderLook { .. }
            | Op::FolderMove { .. }
            | Op::FolderDelete { .. }
            | Op::FolderArchive { .. }
            | Op::FolderUnarchive { .. }
            | Op::FolderGuard { .. }
            | Op::DocAdd { .. }
            | Op::DocMove { .. }
            | Op::DocSaid { .. }
            | Op::DocDelete { .. }
            | Op::DocArchive { .. }
            | Op::DocUnarchive { .. }
            | Op::DocTrash { .. }
            | Op::DocRestore { .. }
            | Op::DocPurge { .. }
            | Op::DocFlag { .. }
            | Op::DocUnflag { .. }
            | Op::IdeaFlag { .. }
            | Op::IdeaUnflag { .. }
            | Op::DocCompacted { .. }
            | Op::DocUncompacted { .. }
            | Op::DocGist { .. }
            | Op::DocProposal { .. }
            | Op::DocLock { .. }
            | Op::DocUnlock { .. }
            | Op::DocSigned { .. }
            | Op::DocTongue { .. }
            | Op::DocEntry { .. } => Some(Layer::Docs),
            Op::AgentDraft { .. }
            | Op::OwnKept { .. }
            | Op::OwnLetGo { .. }
            | Op::AgentLeft { .. }
            | Op::DiaryAgents { .. }
            | Op::DocPolicy { .. }
            | Op::DocAsk { .. }
            | Op::RelayPass { .. }
            | Op::RelayShow { .. }
            | Op::DeviceJoin { .. }
            | Op::DeviceRemove { .. }
            | Op::DeviceHost { .. }
            | Op::DeviceKey { .. }
            | Op::DeviceRotate { .. }
            | Op::DeviceNamed { .. }
            | Op::Signed { .. }
            | Op::SharingKept { .. }
            | Op::SharingForgotten { .. }
            | Op::AttachKept { .. }
            | Op::AttachLetGo { .. }
            | Op::AttachRetire { .. }
            | Op::StoresJoined { .. }
            | Op::DeviceRelease { .. }
            | Op::CloudSealed { .. }
            | Op::ShareKey { .. }
            | Op::ShareRoot { .. }
            | Op::ShareCertified { .. }
            | Op::ShareRevoked { .. } => None,
        }
    }
}

enum Paper {
    Doc(DocId),
    Folder(FolderId),
}

impl Op {
    /// Whether it is of a folder or a list, where other things are.
    pub fn about_a_place(&self) -> bool {
        matches!(self.about_which(), Some(Paper::Folder(_)))
            || matches!(
                self,
                Op::ListAdd { .. }
                    | Op::ListRename { .. }
                    | Op::ListLook { .. }
                    | Op::ListArchive { .. }
                    | Op::ListUnarchive { .. }
                    | Op::ListDelete { .. }
            )
    }

    fn about_which(&self) -> Option<Paper> {
        Some(match self {
            Op::FolderAdd { id, .. }
            | Op::FolderRename { id, .. }
            | Op::FolderLook { id, .. }
            | Op::FolderMove { id, .. }
            | Op::FolderDelete { id }
            | Op::FolderArchive { id }
            | Op::FolderUnarchive { id }
            | Op::FolderGuard { id, .. } => Paper::Folder(*id),
            Op::DocAdd { id, .. }
            | Op::DocMove { id, .. }
            | Op::DocSaid { id, .. }
            | Op::DocDelete { id }
            | Op::DocArchive { id }
            | Op::DocUnarchive { id }
            | Op::DocTrash { id, .. }
            | Op::DocRestore { id }
            | Op::DocPurge { id, .. }
            | Op::DocFlag { id, .. }
            | Op::DocUnflag { id }
            | Op::IdeaFlag { id, .. }
            | Op::IdeaUnflag { id, .. }
            | Op::DocCompacted { id, .. }
            | Op::DocUncompacted { id }
            | Op::DocGist { id, .. }
            | Op::DocProposal { id, .. }
            | Op::DocLock { id }
            | Op::DocUnlock { id }
            | Op::DocSigned { id, .. }
            | Op::DocTongue { id, .. }
            | Op::DocEntry { id, .. } => Paper::Doc(*id),
            _ => return None,
        })
    }
}

const MOST_READ: u64 = 4 * 1024 * 1024;

fn lengths(print: &str) -> Vec<(PathBuf, u64)> {
    print
        .split('|')
        .filter_map(|part| {
            let (at, len) = part.rsplit_once(':')?;
            Some((PathBuf::from(at), len.parse().ok()?))
        })
        .collect()
}

/// What grew between two prints of the store, read only past where each segment stood.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Written {
    pub layers: BTreeSet<Layer>,
    pub tasks: BTreeSet<TaskId>,
    pub docs: BTreeSet<DocId>,
    pub folders: BTreeSet<FolderId>,
    pub lists: BTreeSet<ListId>,
    pub unnamed: bool,
    /// A segment nobody read: anything may have been written, documents too.
    pub unread: bool,
}

impl Written {
    fn whole(&mut self) {
        self.layers.extend([Layer::Tasks, Layer::Docs]);
        self.unnamed = true;
        self.unread = true;
    }

    fn took(&mut self, event: &Event) {
        let Some(layer) = event.op.layer() else {
            return;
        };
        self.layers.insert(layer);
        let of_a_list = matches!(
            event.op,
            Op::ListAdd { .. }
                | Op::ListRename { .. }
                | Op::ListLook { .. }
                | Op::ListArchive { .. }
                | Op::ListUnarchive { .. }
                | Op::ListDelete { .. }
        );
        match (layer, event.op.about_whom()) {
            (Layer::Tasks, Some(list)) if of_a_list => {
                self.lists.insert(list);
                self.unnamed = true;
            }
            (Layer::Tasks, Some(task)) => {
                self.tasks.insert(task);
            }
            (Layer::Tasks, None) => self.unnamed = true,
            (Layer::Docs, _) => match event.op.about_which() {
                Some(Paper::Doc(id)) => {
                    self.docs.insert(id);
                }
                Some(Paper::Folder(id)) => {
                    self.folders.insert(id);
                }
                None => self.unread = true,
            },
        }
    }
}

pub fn written_between(before: &str, now: &str) -> Written {
    let was = lengths(before);
    let mut written = Written::default();
    let mut left = MOST_READ;
    for (at, len) in lengths(now) {
        let from = match was.iter().find(|(path, _)| *path == at) {
            Some((_, had)) if *had == len => continue,
            Some((_, had)) if *had < len => *had,
            _ => 0,
        };
        // A segment met whole, as from a machine first joined, is not parsed on the watch's thread: it wrote both.
        if len - from > left {
            written.whole();
            break;
        }
        left -= len - from;
        let Ok(events) = crate::store::read_tail(&at, from) else {
            written.whole();
            continue;
        };
        for event in &events {
            written.took(event);
        }
    }
    written
}

#[cfg(test)]
#[path = "layer_test.rs"]
mod tests;
