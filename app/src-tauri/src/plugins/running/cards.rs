use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use tisty_core::api::syncing::agents;
use tisty_core::model::{FolderId, Kept};
use tisty_core::{Paths, State};
use tisty_plugin::cards::{Card, may_show};
use tisty_plugin::keeping::Chosen;
use tisty_plugin::record::Installed;
use tisty_plugin::stands::Stands;

use crate::answers::agents_sync;
use crate::plugins::door::reach::doc_reached;
use crate::plugins::kept::agent_places::place_named;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::folders::Given;
use crate::plugins::kept::sheets::{Sheets, shown_kinds};
use crate::plugins::running::open::Opened;
use crate::wiring::agents::Homes;
use crate::{Session, held};

#[derive(Default)]
pub struct Cards {
    open: Mutex<Vec<Brought>>,
}

struct Brought {
    plugin: String,
    cards: Vec<Card>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Mounted {
    plugin: String,
    card: String,
    entry: String,
    /// Any other is signed with the name of its plugin.
    official: bool,
}

impl Cards {
    pub fn keep<'a>(&self, open: impl Iterator<Item = (&'a Installed, &'a Opened)>) {
        *self.open.lock().unwrap_or_else(PoisonError::into_inner) = open
            .filter(|(_, opened)| !opened.contributes.cards.is_empty())
            .map(|(record, opened)| Brought {
                plugin: record.id.clone(),
                cards: opened.contributes.cards.clone(),
            })
            .collect();
    }

    /// The card that takes the place of what Tisty draws over that document: of whoever shows its folder, or none.
    pub fn for_doc(
        &self,
        approved: &Approved,
        (keeper, root): (&str, Stands),
        state: &State,
        kept: &Kept,
    ) -> Option<Mounted> {
        self.drawn(approved, keeper, |card| card.root == root, state, kept)
    }

    /// The card over the type of that document, of the first of its types that has one it may be shown.
    pub fn for_type(
        &self,
        approved: &Approved,
        kinds: Vec<String>,
        carder: impl Fn(&str) -> Option<String>,
        state: &State,
        kept: &Kept,
    ) -> Option<Mounted> {
        kinds.into_iter().find_map(|kind| {
            let over = |card: &Card| card.kind.as_deref() == Some(&kind);
            self.drawn(approved, &carder(&kind)?, over, state, kept)
        })
    }

    fn has_one(&self, approved: &Approved, plugin: &str, root: Stands) -> bool {
        if !approved.record(plugin).is_some_and(|one| may_show(&one)) {
            return false;
        }
        let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        open.iter()
            .any(|one| one.plugin == plugin && one.cards.iter().any(|card| card.root == root))
    }

    fn drawn(
        &self,
        approved: &Approved,
        plugin: &str,
        which: impl Fn(&Card) -> bool,
        state: &State,
        kept: &Kept,
    ) -> Option<Mounted> {
        let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let one = open.iter().find(|one| one.plugin == plugin)?;
        let card = one.cards.iter().find(|card| which(card))?;
        let record = approved.record(&one.plugin)?;
        (may_show(&record) && doc_reached(state, &record, kept)).then(|| Mounted {
            plugin: one.plugin.clone(),
            card: card.id.clone(),
            entry: card.entry.clone(),
            official: record.is_official(),
        })
    }
}

// A page sits wherever the document it belongs to sits.
pub(crate) fn folder_of(state: &State, kept: &Kept) -> Option<FolderId> {
    let up = kept.page_of.and_then(|up| state.docs.get(&up));
    up.map_or(kept.folder, |up| up.folder)
}

/// Who shows the folder a document is in, and which of the folders it shows that is.
fn shower(
    state: &State,
    kept: &Kept,
    keeper: impl FnOnce() -> Option<String>,
    given: &Given<'_>,
) -> Option<(String, Stands)> {
    if agents::holds(state, kept) {
        return Some((keeper()?, Stands::Agents));
    }
    let (_, plugin) = given.over(folder_of(state, kept)?)?;
    Some((plugin.to_owned(), Stands::Chosen))
}

#[tauri::command(async)]
pub fn plugin_card(
    session: tauri::State<'_, Mutex<Session>>,
    cards: tauri::State<'_, Cards>,
    sheets: tauri::State<'_, Sheets>,
    approved: tauri::State<'_, Approved>,
    file: String,
) -> Option<Mounted> {
    let (state, paths) = {
        let now = held(&session);
        (std::sync::Arc::clone(&now.state), now.paths.clone())
    };
    let private = paths.private();
    let kept = state.papers().find(|kept| kept.file == file)?;
    let given = Given::read(&state, &private, &paths.plugins());
    let choice = (&Chosen::read(&private), &given);
    card_over((&cards, &sheets), &approved, choice, (&state, &paths), kept)
}

/// The folder goes before the type. One whose plugin has no card for it, or may show none, leaves room for that of the type.
fn card_over(
    (cards, sheets): (&Cards, &Sheets),
    approved: &Approved,
    (chosen, given): (&Chosen, &Given<'_>),
    (state, paths): (&State, &Paths),
    kept: &Kept,
) -> Option<Mounted> {
    let of_agents = agents::holds(state, kept);
    let folder = shower(state, kept, || sheets.keeper(approved, chosen), given);
    match folder.filter(|(plugin, root)| of_agents || cards.has_one(approved, plugin, *root)) {
        Some((plugin, root)) => cards.for_doc(approved, (&plugin, root), state, kept),
        None if of_agents => None,
        None => {
            let kinds = shown_kinds(&paths.docs(), state, kept);
            let carder = |kind: &str| sheets.carder(approved, chosen, kind);
            cards.for_type(approved, kinds, carder, state, kept)
        }
    }
}

// A plugin knows each place from a folder it can name, and the window by its whole path.
#[tauri::command(async)]
pub fn plugin_card_place(at: String, among: Vec<String>) -> Option<String> {
    place_told(&agents_sync::homes().ok()?, &at, among)
}

fn place_told(homes: &Homes, at: &str, among: Vec<String>) -> Option<String> {
    among.into_iter().find(|one| place_named(homes, one) == at)
}

#[cfg(test)]
#[path = "cards_test.rs"]
mod tests;
