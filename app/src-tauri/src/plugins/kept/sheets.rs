//! Which plugins bring a sheet, a card or a tree for a type of document, and the one the person chose for each.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use tisty_core::State;
use tisty_core::api::documents::docs;
use tisty_core::api::documents::policy;
use tisty_core::model::Kept;
use tisty_markdown::front;
use tisty_plugin::cards::may_show as card_let;
use tisty_plugin::contributes::Contributes;
use tisty_plugin::keeping::{Chosen, FOLDER, Offer, holder, may_keep_folder};
use tisty_plugin::record::Installed;
use tisty_plugin::sheets::{Sheet, makes, may_show, owner_of};
use tisty_plugin::stands::Stands;

use super::approved::Approved;

pub(crate) const WRITES: &str = "docs.write";
/// The card over a type, chosen for apart from its sheet: taking one away leaves the other. No type can be named so.
pub(crate) const CARD: &str = "card:";

#[derive(Default)]
pub struct Sheets {
    open: Mutex<Vec<Brought>>,
}

#[derive(Debug, Clone, PartialEq)]
struct Brought {
    plugin: String,
    official: bool,
    sheets: Vec<Sheet>,
    card: bool,
    tree: bool,
    /// The types of document it has a card over.
    cards: BTreeSet<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Way {
    pub(crate) kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) plugin: Option<String>,
    pub(crate) plain: bool,
    pub(crate) others: Vec<String>,
    pub(crate) fresh: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Rowed {
    pub(crate) kind: String,
    pub(crate) plugin: String,
}

impl Sheets {
    pub fn keep<'a>(&self, open: impl Iterator<Item = (&'a Installed, &'a Contributes)>) {
        *self.open.lock().unwrap_or_else(PoisonError::into_inner) = open
            .map(|(record, adds)| Brought {
                plugin: record.id.clone(),
                official: record.is_official(),
                sheets: adds.sheets.clone(),
                card: adds.cards.iter().any(|one| one.root == Stands::Agents),
                tree: adds.trees.iter().any(|one| one.root == Stands::Agents),
                cards: adds
                    .cards
                    .iter()
                    .filter_map(|one| one.kind.clone())
                    .collect(),
            })
            .filter(|one| one.card || one.tree || !one.sheets.is_empty() || !one.cards.is_empty())
            .collect();
    }

    fn keepers(&self, approved: &Approved) -> Vec<Offer> {
        let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        open.iter()
            .filter(|one| {
                let record = approved.record(&one.plugin);
                record.is_some_and(|record| may_keep_folder(&record, one.card, one.tree))
            })
            .map(|one| Offer {
                plugin: one.plugin.clone(),
                official: one.official,
            })
            .collect()
    }

    /// The plugin that shows the folder of the agents, or none where nobody does.
    pub fn keeper(&self, approved: &Approved, chosen: &Chosen) -> Option<String> {
        holder(FOLDER, chosen, &self.keepers(approved)).map(|one| one.plugin.clone())
    }

    fn with_a_card(&self, approved: &Approved, kind: &str) -> Vec<Offer> {
        let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let may = |one: &Brought| approved.record(&one.plugin).is_some_and(|it| card_let(&it));
        open.iter()
            .filter(|one| one.cards.contains(kind) && may(one))
            .map(|one| Offer {
                plugin: one.plugin.clone(),
                official: one.official,
            })
            .collect()
    }

    /// The plugin whose card goes over that type of document, or none where nobody's does.
    pub fn carder(&self, approved: &Approved, chosen: &Chosen, kind: &str) -> Option<String> {
        let offers = self.with_a_card(approved, kind);
        carded_by(chosen, kind, &offers).map(|one| one.plugin.clone())
    }

    pub(crate) fn offers(&self, approved: &Approved, kind: &str) -> Vec<Offer> {
        if let Some(kind) = kind.strip_prefix(CARD) {
            return self.with_a_card(approved, kind);
        }
        match kind {
            FOLDER => self.keepers(approved),
            _ => self
                .offered(approved, kind)
                .into_iter()
                .map(|(offer, ..)| offer)
                .collect(),
        }
    }

    fn offered(&self, approved: &Approved, kind: &str) -> Vec<(Offer, Installed, Sheet)> {
        let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        open.iter()
            .filter_map(|one| {
                let record = approved.record(&one.plugin)?;
                let sheet = one.sheets.iter().find(|sheet| sheet.kind == kind)?;
                may_show(&record, kind).then(|| {
                    let offer = Offer {
                        plugin: one.plugin.clone(),
                        official: one.official,
                    };
                    (offer, record, sheet.clone())
                })
            })
            .collect()
    }

    fn contested(&self) -> BTreeSet<String> {
        let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = open.iter().any(|one| one.card || one.tree);
        let cards = open
            .iter()
            .flat_map(|one| one.cards.iter().map(move |kind| (one, kind)))
            .filter(|(one, kind)| owner_of(kind) != Some(&one.plugin))
            .map(|(_, kind)| format!("{CARD}{kind}"));
        open.iter()
            .flat_map(|one| one.sheets.iter().map(move |sheet| (one, sheet)))
            .filter(|(one, sheet)| owner_of(&sheet.kind) != Some(&one.plugin))
            .map(|(_, sheet)| sheet.kind.clone())
            .chain(cards)
            .chain(folder.then(|| FOLDER.to_owned()))
            .collect()
    }

    pub fn ways(&self, approved: &Approved, chosen: &Chosen) -> Vec<Way> {
        // One the person left as Markdown keeps its way back, also once only its maker offers it.
        let plain = chosen.kinds.iter().filter(|(_, one)| one.is_none());
        let mut contested = self.contested();
        contested.extend(plain.map(|(kind, _)| kind.clone()));
        contested
            .into_iter()
            .filter_map(|kind| {
                let kind = kind.as_str();
                let offers = self.offers(approved, kind);
                let holds = held_by(approved, chosen, kind, &offers).map(|one| one.plugin.clone());
                let plain = kind != FOLDER && chosen.kinds.get(kind) == Some(&None);
                if offers.is_empty() {
                    return None;
                }
                let others: Vec<String> = offers
                    .into_iter()
                    .map(|one| one.plugin)
                    .filter(|one| Some(one) != holds.as_ref())
                    .collect();
                let told = chosen.told.get(kind);
                let fresh = others
                    .iter()
                    .filter(|one| !told.is_some_and(|told| told.contains(*one)))
                    .cloned()
                    .collect();
                Some(Way {
                    kind: kind.to_owned(),
                    plugin: holds,
                    plain,
                    others,
                    fresh,
                })
            })
            .collect()
    }

    /// Whether the plugin draws that type because the person chose it. The one that makes the type needs no choice, and
    /// another that draws it for want of any other was not chosen.
    pub fn chose(
        &self,
        approved: &Approved,
        chosen: &Chosen,
        kind: &str,
        record: &Installed,
    ) -> bool {
        let named = || {
            let one = chosen.kinds.get(kind).and_then(Option::as_ref);
            one == Some(&record.id)
        };
        self.shown_by(approved, chosen, kind)
            .is_some_and(|(shows, _)| shows.id == record.id)
            && (makes(record, kind) || named())
    }

    /// The types with an entry in the sidebar, each with the plugin that shows it.
    pub fn rows(&self, approved: &Approved, chosen: &Chosen) -> Vec<Rowed> {
        let kinds: BTreeSet<String> = {
            let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
            let all = open.iter().flat_map(|one| one.sheets.iter());
            all.map(|sheet| sheet.kind.clone()).collect()
        };
        kinds
            .into_iter()
            .filter_map(|kind| {
                let (record, sheet) = self.shown_by(approved, chosen, &kind)?;
                sheet.row.map(|_| Rowed {
                    kind,
                    plugin: record.id,
                })
            })
            .collect()
    }

    pub(crate) fn shown_by(
        &self,
        approved: &Approved,
        chosen: &Chosen,
        kind: &str,
    ) -> Option<(Installed, Sheet)> {
        let offered = self.offered(approved, kind);
        let offers: Vec<Offer> = offered.iter().map(|(one, ..)| one.clone()).collect();
        let holds = held_by(approved, chosen, kind, &offers)?.plugin.clone();
        offered
            .into_iter()
            .find(|(one, ..)| one.plugin == holds)
            .map(|(_, record, sheet)| (record, sheet))
    }
}

/// Whether it writes in no document. One that writes in others and may not in this one still leaves it as Markdown.
pub(crate) fn only_reads(record: &Installed) -> bool {
    record.speaks_next() && !record.granted.iter().any(|one| one.id == WRITES)
}

/// The card of whoever a type is of stands by itself. That of any other, whoever made it, only once the person chose it.
fn carded_by<'a>(chosen: &Chosen, kind: &str, offers: &'a [Offer]) -> Option<&'a Offer> {
    let its = |id: &str| offers.iter().find(|one| one.plugin == id);
    let own = || its(owner_of(kind).unwrap_or(kind));
    match chosen.kinds.get(&format!("{CARD}{kind}")) {
        Some(None) => None,
        Some(Some(id)) => its(id).or_else(own),
        None => own(),
    }
}

/// One that only reads takes the type of another once the person says so, or they could no longer write in it unasked.
fn held_by<'a>(
    approved: &Approved,
    chosen: &Chosen,
    kind: &str,
    offers: &'a [Offer],
) -> Option<&'a Offer> {
    if let Some(kind) = kind.strip_prefix(CARD) {
        return carded_by(chosen, kind, offers);
    }
    // A type of Tisty's own names no plugin, and is of the one with its very id, which no other may carry.
    let maker = owner_of(kind).unwrap_or(kind);
    let asks = |one: &Offer| {
        one.plugin != maker
            && approved
                .record(&one.plugin)
                .as_ref()
                .is_some_and(only_reads)
    };
    let picked = |one: &Offer| chosen.picked(kind, &one.plugin);
    holder(kind, chosen, offers).filter(|one| kind == FOLDER || picked(one) || !asks(one))
}

// A document of the person's own that says it is seen as notes is drawn as the ideas are, after any type of its own.
pub(crate) fn shown_kinds(root: &Path, state: &State, kept: &Kept) -> Vec<String> {
    let mut kinds = kinds_of(state, kept);
    let plain = policy::class_unread(state, kept) == policy::DOC;
    if plain && docs::read(root, &kept.file).is_ok_and(|body| front::noted(&body)) {
        kinds.push(policy::IDEAS.to_owned());
    }
    kinds
}

pub fn kinds_of(state: &State, kept: &Kept) -> Vec<String> {
    match policy::class_unread(state, kept) {
        policy::DOC => kept.kinds.clone().unwrap_or_default(),
        class => vec![class.to_owned()],
    }
}
