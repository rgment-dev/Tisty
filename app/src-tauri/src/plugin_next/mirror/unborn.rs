//! A file outside that waits to be a document: where it would be one, and whether it can.

use serde::Serialize;
use tisty_core::api::documents::docs;
use tisty_core::api::syncing::mirror::{Lands, Thing, Why, unsigned};

use super::clashes::Table;
use crate::answers::agent_changes::veiled_text;
use crate::plugin_mirroring::takes_new;

/// The document that a yes makes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct Becomes {
    #[serde(skip)]
    pub(super) title: String,
    /// The folder of Tisty it goes to, or nothing when it goes to none.
    folder: Option<String>,
}

impl Table<'_> {
    fn lands(&self, one: &Thing<'_>) -> Option<Lands> {
        let (by, key, _) = unsigned(one.from)?;
        let mut sets = self.looked.state.mirrors();
        let set = sets.find(|set| *set.whose == by && set.key == key)?;
        let grant = self.book.granted(&set.name(), &set.print());
        set.union?.lands(grant.and_then(|one| one.lands))
    }

    /// What the round would answer to those words.
    pub(super) fn takes_new(&self, one: &Thing<'_>, brings: Option<&str>) -> Result<(), Why> {
        let words = brings.ok_or(Why::Unfit)?;
        let lands = self.lands(one).ok_or(Why::Unagreed)?;
        let record = unsigned(one.from).and_then(|(by, _, _)| self.ground.record(&by));
        let (paths, state) = (&self.looked.paths, &self.looked.state);
        takes_new(paths, state, record.ok_or(Why::Off)?, lands, words)
    }

    pub(super) fn becomes(&self, one: &Thing<'_>, will: &[u8]) -> Option<Becomes> {
        let lands = self
            .lands(one)
            .filter(|_| one.comes.is_some_and(|one| one.new))?;
        let folder = lands
            .folder
            .and_then(|id| self.looked.state.folders.get(&id));
        Some(Becomes {
            title: veiled_text(&docs::titled(&String::from_utf8_lossy(will))),
            folder: folder.map(|one| one.name.clone()),
        })
    }
}
