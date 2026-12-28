use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::State;
use crate::event::{DeviceId, Event, Op};
use crate::model::{DocId, FolderId, Kept};

/// What a document or a folder is to the rules of what it takes: Ideas, the diary and AGENTS each hold only their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Plain,
    Ideas,
    Diary,
    Agents,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Making {
    Doc,
    Diagram,
    Folder,
    Import,
    Parcel,
}

pub const MAKINGS: [Making; 5] = [
    Making::Doc,
    Making::Diagram,
    Making::Folder,
    Making::Import,
    Making::Parcel,
];

pub const PLACES: [Place; 4] = [Place::Plain, Place::Ideas, Place::Diary, Place::Agents];

const ONLY_THEIR_FILES: &str = "agentsHoldOnlyRules";

/// A refusal's code, the same one the window shows and the assistant's door words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ruled(pub &'static str);

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Rules {
    pub makes: Vec<Making>,
    pub pages: bool,
    pub moves: bool,
    pub copies: bool,
    pub goes: bool,
    /// The refusal's code of each rule that says no, as its type declares it.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub says: BTreeMap<&'static str, &'static str>,
}

impl Place {
    fn declared(self) -> Option<&'static crate::kinds::Declaration> {
        match self {
            Place::Ideas => Some(&crate::kinds::IDEAS),
            Place::Diary => Some(&crate::kinds::DIARY),
            Place::Plain | Place::Agents => None,
        }
    }

    // The diary and Ideas take their rules from their declaration; AGENTS keeps its own.
    fn ruled(
        self,
        rule: &'static str,
        allowed: impl Fn(&crate::kinds::Place) -> bool,
    ) -> Result<(), Ruled> {
        match self.declared() {
            Some(kind) if !allowed(&kind.place) => Err(Ruled(kind.refused(rule))),
            _ => Ok(()),
        }
    }

    pub fn makes(self, what: Making) -> Result<(), Ruled> {
        match (self, what) {
            (Place::Agents, _) => Err(Ruled(ONLY_THEIR_FILES)),
            _ => self.ruled("makes", |place| place.makes),
        }
    }

    pub fn takes_pages(self) -> Result<(), Ruled> {
        match self {
            Place::Agents => Err(Ruled(ONLY_THEIR_FILES)),
            _ => self.ruled("takes_pages", |place| place.takes_pages),
        }
    }

    pub fn moves(self) -> Result<(), Ruled> {
        self.ruled("moves", |place| place.moves)
    }

    pub fn copies(self) -> Result<(), Ruled> {
        self.ruled("copies", |place| place.copies)
    }

    pub fn goes(self) -> Result<(), Ruled> {
        self.ruled("goes", |place| place.goes)
    }

    pub fn rules(self) -> Rules {
        let asked = [
            ("pages", self.takes_pages()),
            ("moves", self.moves()),
            ("copies", self.copies()),
            ("goes", self.goes()),
        ];
        Rules {
            makes: MAKINGS
                .into_iter()
                .filter(|one| self.makes(*one).is_ok())
                .collect(),
            pages: self.takes_pages().is_ok(),
            moves: self.moves().is_ok(),
            copies: self.copies().is_ok(),
            goes: self.goes().is_ok(),
            says: asked
                .into_iter()
                .filter_map(|(rule, said)| said.err().map(|why| (rule, why.0)))
                .collect(),
        }
    }
}

/// Where words that come from elsewhere land: only an assistant's own file goes into AGENTS, and the rest in no folder.
pub(crate) fn landing(
    closed: &BTreeSet<FolderId>,
    into: Option<FolderId>,
    body: &str,
) -> Option<FolderId> {
    into.filter(|at| !closed.contains(at) || crate::agents::claimed(body))
}

/// The folders of AGENTS once `ops` are written, with those they make.
pub(crate) fn closed_after(state: &State, ops: &[Op]) -> BTreeSet<FolderId> {
    let mut after = State {
        folders: state.folders.clone(),
        ..State::default()
    };
    let (by, now) = (DeviceId(String::new()), jiff::Timestamp::now());
    for op in ops {
        after.apply(&Event::new(by.clone(), now, op.clone()));
    }
    crate::agents::trees(&after)
}

/// Which books are the diary is read from their words, so it is read once and asked many times.
pub struct Places {
    docs: PathBuf,
    diaries: BTreeSet<DocId>,
    agents: BTreeSet<FolderId>,
}

impl Places {
    pub fn read(docs: &Path, state: &State) -> Self {
        Self {
            docs: docs.to_path_buf(),
            diaries: crate::diary::books(docs, state),
            agents: crate::agents::trees(state),
        }
    }

    /// A page stands where the document it belongs to stands.
    pub fn of_doc(&self, state: &State, kept: &Kept) -> Place {
        let book = kept
            .page_of
            .and_then(|up| state.docs.get(&up))
            .unwrap_or(kept);
        if book.brainstorm {
            return Place::Ideas;
        }
        if self.diaries.contains(&book.id) {
            return Place::Diary;
        }
        self.of_folder(book.folder)
    }

    pub fn of_folder(&self, at: Option<FolderId>) -> Place {
        match at.is_some_and(|at| self.agents.contains(&at)) {
            true => Place::Agents,
            false => Place::Plain,
        }
    }

    /// Hanging `page` under `book` moves the page and fills the book, so both have their say.
    pub fn may_hang(&self, state: &State, page: &Kept, book: &Kept) -> Result<(), Ruled> {
        // A task's words and its steps' pages are the task's: none is hung by hand, nor hangs anything.
        if state.of_a_task(page).is_some() || state.of_a_task(book).is_some() {
            return Err(Ruled("taskKeepsItsPages"));
        }
        self.of_doc(state, page).moves()?;
        self.of_doc(state, book).takes_pages()
    }

    pub fn may_file(&self, state: &State, kept: &Kept) -> Result<(), Ruled> {
        self.of_doc(state, kept).moves()
    }

    /// Only an assistant's own file enters AGENTS; a common one already there keeps its folder or leaves it.
    pub fn may_land(
        &self,
        state: &State,
        kept: &Kept,
        into: Option<FolderId>,
    ) -> Result<(), Ruled> {
        self.may_file(state, kept)?;
        let stays = kept.page_of.is_none() && kept.folder == into;
        match self.of_folder(into) {
            Place::Agents if !stays && !self.of_an_assistant(kept) => Err(Ruled(ONLY_THEIR_FILES)),
            _ => Ok(()),
        }
    }

    fn of_an_assistant(&self, kept: &Kept) -> bool {
        crate::docs::read(&self.docs, &kept.file).is_ok_and(|body| crate::agents::claimed(&body))
    }

    pub fn may_make(&self, into: Option<FolderId>, what: Making) -> Result<(), Ruled> {
        self.of_folder(into).makes(what)
    }

    /// A copy or a translation stands beside the first, so a common document in AGENTS has none.
    pub fn may_copy(&self, state: &State, kept: &Kept) -> Result<(), Ruled> {
        self.may_join(state, kept)?;
        match self.of_doc(state, kept) {
            Place::Agents if !self.of_an_assistant(kept) => Err(Ruled(ONLY_THEIR_FILES)),
            _ => Ok(()),
        }
    }

    /// Every document that `ops` move, such as the languages of one, has to be able to land where they take it.
    pub fn may_carry(&self, state: &State, ops: &[Op]) -> Result<(), Ruled> {
        ops.iter().try_for_each(|op| match op {
            Op::DocMove { id, d } => match (state.docs.get(id), d.folder) {
                (Some(kept), Some(into)) => self.may_land(state, kept, into),
                _ => Ok(()),
            },
            _ => Ok(()),
        })
    }

    pub fn may_join(&self, state: &State, kept: &Kept) -> Result<(), Ruled> {
        self.of_doc(state, kept).copies()
    }

    /// A folder of AGENTS stays inside it, and only one already its own moves in; AGENTS itself moves only among the top folders.
    pub fn may_shelve(
        &self,
        state: &State,
        folder: FolderId,
        into: Option<FolderId>,
    ) -> Result<(), Ruled> {
        let root = crate::agents::roots(state).contains(&folder);
        match (self.of_folder(Some(folder)), self.of_folder(into)) {
            (Place::Agents, Place::Agents) => Ok(()),
            (Place::Agents, _) if root && into.is_none() => Ok(()),
            (Place::Agents, _) => Err(Ruled("agentsKeepTheirFolders")),
            _ => self.may_make(into, Making::Folder),
        }
    }
}

#[cfg(test)]
#[path = "places_test.rs"]
mod tests;
