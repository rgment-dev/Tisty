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

pub use pattern::{Beside, ComputerMark, Pattern, Unfit, Wanted, Ways};

/// What is kept of a header too long to keep: that there is one.
const TOO_LONG: &str = "---";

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
    /// What in a header says whose computer a document is for. One that has that field goes only where its folder says
    /// the same: said by one of the two alone, or not alike, it is for nobody.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marked: Option<ComputerMark>,
    /// Only those first kept in Tisty on this computer, wherever they are now.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub made_here: bool,
    /// A header past the limits of `front::fields` says none, here as everywhere, so its document fits no field.
    #[serde(skip_serializing_if = "Wanted::is_empty")]
    pub fields: Wanted,
    /// What else those fields, or any other, may say. One that says more is held: it may ask for what nobody here knows.
    #[serde(skip_serializing_if = "Beside::is_empty")]
    pub beside: Beside,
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
    /// The plugin that asks: a document only others mark is a `doc` to it.
    pub plugin: &'a str,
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
    /// Those nobody can tell yet: their files are in the cloud or do not open, a header past the limits hides whose
    /// computer they are for, or an assistant that is gone made them. They did not leave the selection.
    pub unread: Vec<&'a Kept>,
    /// Those that are all that is asked, but a field `beside` names says something nobody here knows, or says twice what
    /// is asked of it or whose computer it is for. They did not leave the selection either.
    pub strange: Vec<&'a Kept>,
}

/// The headers read for several selections answered together, so each file is looked at once.
#[derive(Debug, Default)]
pub struct Headers(BTreeMap<DocId, Option<String>>);

impl Headers {
    pub fn read(&mut self, root: &Path, cache: Option<&Cache>, docs: &[&Kept]) {
        let fresh: Vec<&Kept> = (docs.iter().copied())
            .filter(|kept| !self.0.contains_key(&kept.id))
            .collect();
        let mut found = headers(root, cache, &fresh);
        self.0
            .extend(fresh.iter().map(|kept| (kept.id, found.remove(&kept.id))));
    }

    /// The header of one already read, or nothing when it did not open.
    pub fn of(&self, id: DocId) -> Option<&str> {
        self.0.get(&id)?.as_deref()
    }
}

impl Selection {
    pub fn over<'s>(&self, sight: &Sight<'s, '_>) -> Selected<'s> {
        self.over_read(sight, &mut Headers::default())
    }

    /// The same, with the headers another selection already read.
    pub fn over_read<'s>(&self, sight: &Sight<'s, '_>, headers: &mut Headers) -> Selected<'s> {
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
        headers.read(sight.root, sight.cache, &asked);
        let asked: BTreeSet<DocId> = asked.iter().map(|kept| kept.id).collect();
        let mut selected = Selected::default();
        for kept in near {
            let header = asked.contains(&kept.id).then(|| headers.of(kept.id));
            let header = header.flatten().map(str::to_owned);
            let told = header.as_deref().is_some_and(|one| self.tells(one));
            if (!told && self.judges(state, kept)) || (self.made_here && homeless(state, kept)) {
                selected.unread.push(kept);
                continue;
            }
            if header
                .as_deref()
                .is_some_and(|one| self.torn(sight, kept, one))
            {
                selected.strange.push(kept);
                continue;
            }
            let Some(one) = self.picked(sight, kept, header) else {
                continue;
            };
            let fields = front::fields(one.header.as_deref().unwrap_or_default());
            match self.beside.strange(&self.fields, &fields) {
                true => selected.strange.push(kept),
                false => selected.picked.push(one),
            }
        }
        selected
    }

    /// What each named part takes of the words a document has now, or nothing when its header no longer says what is asked.
    pub fn parts(
        &self,
        state: &State,
        kept: &Kept,
        body: &str,
    ) -> Option<BTreeMap<String, String>> {
        let header = front::span(body).map_or("", |at| &body[at]);
        let fields = front::fields(header);
        let known = !self.beside.strange(&self.fields, &fields);
        match self.tells(header) && known && self.agrees(state, kept, &fields) {
            true => self.fields.caught(&fields),
            false => None,
        }
    }

    /// The same of one that is not kept yet, when it is in the folder and nothing but its fields is asked for.
    pub(crate) fn caught(&self, body: &str) -> Option<BTreeMap<String, String>> {
        self.fields.caught(&front::fields(body))
    }

    /// All that is known of a document with its file closed.
    pub(crate) fn near(&self, sight: &Sight<'_, '_>, kept: &Kept) -> bool {
        let up = folders_up(sight.state, kept);
        let computer = || match computer_of(sight.state, &up) {
            None => self.computers.contains(&Computer::Everyone),
            Some(one) => one == sight.computer && self.computers.contains(&Computer::This),
        };
        // An assistant writes on the computer that hosts it, so what it made was made here too.
        let made_here = || {
            let by = kept.made_by.as_ref();
            by.map(|one| sight.state.hosts.get(one).unwrap_or(one)) == Some(sight.computer)
                || homeless(sight.state, kept)
        };
        (self.docs.is_empty() || self.docs.contains(&kept.id))
            && self.parent.is_none_or(|id| kept.page_of == Some(id))
            && self.folder.is_none_or(|id| up.contains(&id))
            && self.tags.iter().all(|tag| kept.tags.contains(tag))
            && (self.computers.is_empty() || computer())
            && (!self.made_here || made_here())
    }

    /// Whether only its header can tell if it is one of them.
    fn judges(&self, state: &State, kept: &Kept) -> bool {
        let unmarked = || kept.kinds.is_none() && policy::class_unread(state, kept) == policy::DOC;
        !self.fields.is_empty()
            || !self.beside.is_empty()
            || self.mark().is_some()
            || (!self.kinds.is_empty() && unmarked())
    }

    // One past the limits may name a computer, or say what nobody knows, and nobody would see it.
    fn tells(&self, header: &str) -> bool {
        (self.mark().is_none() && self.beside.is_empty())
            || !(header == TOO_LONG || front::past(header))
    }

    /// Whether it is all that is asked, but says twice, and not alike, one of the things only one can be.
    fn torn(&self, sight: &Sight<'_, '_>, kept: &Kept, header: &str) -> bool {
        if self.beside.is_empty() {
            return false;
        }
        let state = sight.state;
        let fields = front::fields(header);
        let folder = folders_up(state, kept);
        let mark = self.mark().filter(|one| self.beside.names(one.field()));
        let computers = mark.is_some_and(|one| one.torn(&fields, computer_of(state, &folder)));
        (computers || self.beside.torn(&self.fields, &fields))
            && (computers || self.agrees(state, kept, &fields))
            && self.fields.said_by(&fields)
            && (self.kinds.is_empty() || self.of_a_kind(sight, kept, header))
    }

    fn agrees(&self, state: &State, kept: &Kept, fields: &[front::Field]) -> bool {
        self.mark()
            .is_none_or(|one| one.agrees(fields, computer_of(state, &folders_up(state, kept))))
    }

    /// Whether its header and its folder say that a document is for one computer, as whoever asks declared it.
    pub(crate) fn for_one_computer(&self, state: &State, kept: &Kept, body: &str) -> bool {
        let there = |one: &ComputerMark| one.is_in(&front::fields(body));
        self.mark().is_some_and(there) && computer_of(state, &folders_up(state, kept)).is_some()
    }

    fn mark(&self) -> Option<&ComputerMark> {
        self.marked.as_ref().filter(|_| !self.computers.is_empty())
    }

    fn picked<'a>(
        &self,
        sight: &Sight<'_, '_>,
        kept: &'a Kept,
        header: Option<String>,
    ) -> Option<Picked<'a>> {
        let said = header.as_deref().unwrap_or_default();
        if !self.kinds.is_empty() && !self.of_a_kind(sight, kept, said) {
            return None;
        }
        let fields = front::fields(said);
        if !self.agrees(sight.state, kept, &fields) {
            return None;
        }
        let parts = self.fields.caught(&fields)?;
        let head = !self.head.is_empty() && self.head.caught(&fields).is_some();
        Some(Picked {
            kept,
            header,
            parts,
            head,
        })
    }

    fn of_a_kind(&self, sight: &Sight<'_, '_>, kept: &Kept, header: &str) -> bool {
        let class = policy::class_unread(sight.state, kept);
        if class != policy::DOC {
            return self.kinds.contains(class);
        }
        let marks = kept.kinds.clone().unwrap_or_else(|| front::kinds(header));
        let own = |one: &String| {
            let rest = one.strip_prefix(sight.plugin);
            rest.is_some_and(|rest| rest.starts_with('/'))
        };
        marks.iter().any(|one| self.kinds.contains(one))
            || (self.kinds.contains(policy::DOC) && !marks.iter().any(own))
    }
}

/// Whether an assistant made it whose computer is not known any more, as when the person shut it out.
fn homeless(state: &State, kept: &Kept) -> bool {
    let by = kept.made_by.as_ref();
    by.is_some_and(|one| state.assistants.contains(one) && !state.hosts.contains_key(one))
}

fn computer_of<'s>(state: &'s State, up: &[FolderId]) -> Option<&'s DeviceId> {
    up.iter()
        .find_map(|id| state.folders.get(id)?.computer.as_ref())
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
    Some(match front::span(&body) {
        Some(at) if at.len() <= front::OWN_BLOCK_AT_MOST => body[at].to_owned(),
        Some(_) => TOO_LONG.to_owned(),
        None => String::new(),
    })
}

#[cfg(test)]
#[path = "selecting_test.rs"]
mod tests;
