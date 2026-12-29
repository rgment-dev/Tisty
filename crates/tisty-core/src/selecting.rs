//! Which documents say what somebody asks for: one selection for every list, live view or mirror of them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use tisty_markdown::front;

use crate::State;
use crate::cache::{Cache, Headed};
use crate::event::DeviceId;
use crate::model::{DocId, FolderId, Kept, Tag};
use crate::policy;

mod pattern;

pub use pattern::{Pattern, Unfit, Wanted, Ways};

/// Whose computer the folder of a document is for: this one, or none in particular.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Computer {
    This,
    Everyone,
}

/// What a document has to be. All of it holds at once, and what is left out asks for nothing.
/// One written by a later Tisty that asks for more is not read at all: read in part, it would take in too much.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Selection {
    /// One of these.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub docs: BTreeSet<DocId>,
    /// In it or in any folder below.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<FolderId>,
    /// A page of that document.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<DocId>,
    /// Any of these types: a plugin's by its mark, or `diary`, `ideas` and `doc` for Tisty's own.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub kinds: BTreeSet<String>,
    /// Every one of these tags.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub tags: BTreeSet<Tag>,
    /// Any of these; both leave out what is for another computer.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub computers: BTreeSet<Computer>,
    /// A header past the limits of `front::fields` says none, here as everywhere, so its document fits no field.
    #[serde(skip_serializing_if = "Wanted::is_empty")]
    pub fields: Wanted,
    /// What tells the document that goes before the others of its group. It leaves none out.
    #[serde(skip_serializing_if = "Wanted::is_empty")]
    pub head: Wanted,
}

/// Where the documents are looked at from. `reaches` says which of them whoever asks may read: any other is not opened,
/// counted or told apart from one that does not exist.
pub struct Sight<'s, 'a> {
    pub state: &'s State,
    pub root: &'a Path,
    pub cache: Option<&'a Cache>,
    pub computer: &'a DeviceId,
    pub reaches: &'a dyn Fn(&Kept) -> bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Picked<'a> {
    pub kept: &'a Kept,
    /// The very header it was judged by, or none when nothing asked for it or it did not open.
    pub header: Option<String>,
    /// What each named part of the fields took.
    pub parts: BTreeMap<String, String>,
    pub head: bool,
}

/// Both by id, so every computer sees them in one order.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Selected<'a> {
    pub picked: Vec<Picked<'a>>,
    /// Those nobody can tell yet, as their files are in the cloud or do not open. They did not leave the selection.
    pub unread: Vec<&'a Kept>,
}

impl Selection {
    pub fn over<'s>(&self, sight: &Sight<'s, '_>) -> Selected<'s> {
        let state = sight.state;
        let parent = self.parent.map(|id| state.docs.get(&id));
        if parent.is_some_and(|one| !one.is_some_and(sight.reaches)) {
            return Selected::default();
        }
        let near: Vec<&Kept> = state
            .papers()
            .filter(|kept| self.near(sight, kept) && (sight.reaches)(kept))
            .collect();
        let asked: Vec<&Kept> = near
            .iter()
            .copied()
            .filter(|kept| !self.head.is_empty() || self.judges(state, kept))
            .collect();
        let mut headers = headers(sight.root, sight.cache, &asked);
        let mut selected = Selected::default();
        for kept in near {
            let header = headers.remove(&kept.id);
            match header.is_none() && self.judges(state, kept) {
                true => selected.unread.push(kept),
                false => selected.picked.extend(self.picked(state, kept, header)),
            }
        }
        selected
    }

    /// What each named part takes of a body, or nothing when its fields say something else.
    pub fn parts(&self, body: &str) -> Option<BTreeMap<String, String>> {
        self.fields.caught(&front::fields(body))
    }

    /// All that is known of a document with its file closed.
    fn near(&self, sight: &Sight<'_, '_>, kept: &Kept) -> bool {
        let up = folders_up(sight.state, kept);
        let computer = || match computer_of(sight.state, &up) {
            None => self.computers.contains(&Computer::Everyone),
            Some(one) => one == sight.computer && self.computers.contains(&Computer::This),
        };
        (self.docs.is_empty() || self.docs.contains(&kept.id))
            && self.parent.is_none_or(|id| kept.page_of == Some(id))
            && self.folder.is_none_or(|id| up.contains(&id))
            && self.tags.iter().all(|tag| kept.tags.contains(tag))
            && (self.computers.is_empty() || computer())
    }

    /// Whether only its header can tell if it is one of them.
    fn judges(&self, state: &State, kept: &Kept) -> bool {
        let unmarked = || kept.kinds.is_none() && policy::class_unread(state, kept) == policy::DOC;
        !self.fields.is_empty() || (!self.kinds.is_empty() && unmarked())
    }

    fn picked<'a>(
        &self,
        state: &State,
        kept: &'a Kept,
        header: Option<String>,
    ) -> Option<Picked<'a>> {
        let said = header.as_deref().unwrap_or_default();
        if !self.kinds.is_empty() && !self.of_a_kind(state, kept, said) {
            return None;
        }
        let fields = front::fields(said);
        let parts = self.fields.caught(&fields)?;
        let head = !self.head.is_empty() && self.head.caught(&fields).is_some();
        Some(Picked {
            kept,
            header,
            parts,
            head,
        })
    }

    fn of_a_kind(&self, state: &State, kept: &Kept, header: &str) -> bool {
        let class = policy::class_unread(state, kept);
        if class != policy::DOC {
            return self.kinds.contains(class);
        }
        let marks = kept.kinds.clone().unwrap_or_else(|| front::kinds(header));
        match marks.is_empty() {
            true => self.kinds.contains(policy::DOC),
            false => marks.iter().any(|one| self.kinds.contains(one)),
        }
    }
}

fn computer_of<'s>(state: &'s State, up: &[FolderId]) -> Option<&'s DeviceId> {
    up.iter()
        .find_map(|id| state.folders.get(id)?.computer.as_ref())
}

/// Whether the folder it is in, or any above, is for one computer.
pub(crate) fn of_a_computer(state: &State, kept: &Kept) -> bool {
    computer_of(state, &folders_up(state, kept)).is_some()
}

fn folders_up(state: &State, kept: &Kept) -> Vec<FolderId> {
    let mut up = Vec::new();
    let mut at = kept.folder;
    while let Some(id) = at.filter(|id| !up.contains(id)) {
        up.push(id);
        at = state.folders.get(&id).and_then(|one| one.parent);
    }
    up
}

/// The header of each document, its marks with it, empty where there is none. One whose file does not open, or is still
/// in the cloud, is left out. Each file is opened once, and again only when it or its words change.
pub fn headers(root: &Path, cache: Option<&Cache>, docs: &[&Kept]) -> BTreeMap<DocId, String> {
    let mut read = Vec::new();
    let all = docs
        .iter()
        .filter_map(|kept| {
            let print = kept.print.as_deref().unwrap_or_default();
            let stamp = format!("{} {print}", crate::docs::told_of(root, &kept.file)?);
            if let Some(said) = cache.and_then(|one| one.header(&kept.file, &stamp)) {
                return Some((kept.id, said));
            }
            let said = opened(root, &kept.file)?;
            read.push(Headed {
                id: kept.file.clone(),
                stamp,
                said: said.clone(),
            });
            Some((kept.id, said))
        })
        .collect();
    if let Some(cache) = cache {
        cache.note_headers(&read);
    }
    all
}

// One still in the cloud is not brought down only to be judged.
fn opened(root: &Path, file: &str) -> Option<String> {
    let at = crate::docs::resolve(root, file).ok()?;
    if crate::holes::a_hole(&at) {
        return None;
    }
    let body = crate::docs::read(root, file).ok()?;
    let header = front::span(&body).filter(|at| at.len() <= front::OWN_BLOCK_AT_MOST);
    Some(header.map(|at| body[at].to_owned()).unwrap_or_default())
}

#[cfg(test)]
#[path = "selecting_test.rs"]
mod tests;
