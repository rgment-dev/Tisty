use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::Refusal;
use crate::ahead::{self, Ahead, Fits, SaidAhead, fits};
use crate::around::{DocOption, Panel};
use crate::calls::{Call, agents, docs, links, mirror, reviews};
use crate::contributes::{bad, entry, keyed, root_read, title};
use crate::documents::DocumentType;
use crate::manifest::{Permission, type_well_formed};
use crate::record::Installed;
use crate::sheets::owner_of;
use crate::stands::Stands;

pub const PERMISSION: &str = "ui.cards";
/// The tallest a card may ask to be, in pixels.
pub const TALLEST: u64 = 2_400;

const KIND: &str = "cards";
pub(crate) const MOST: usize = 5;

/// What a card may have asked for before its page is there: only reads of the document it is of, whose id Tisty gives.
pub(crate) const AHEAD: &[(&str, Fits)] = &[
    (docs::DocsGet::NAME, fits::<docs::DocsGet>),
    (links::LinksGetCard::NAME, fits::<links::LinksGetCard>),
    (agents::AgentsGet::NAME, fits::<agents::AgentsGet>),
    (
        agents::AgentsGetChanges::NAME,
        fits::<agents::AgentsGetChanges>,
    ),
    (mirror::MirrorList::NAME, fits::<mirror::MirrorList>),
    (reviews::ReviewsList::NAME, fits::<reviews::ReviewsList>),
];

/// How each of those names its document: one that takes things of several kinds says it is a document.
fn of_its_document(method: &str) -> Map<String, Value> {
    let (field, document) = match method {
        mirror::MirrorList::NAME | reviews::ReviewsList::NAME => {
            ("of", json!({"doc": "a-document.md"}))
        }
        _ => ("id", json!("a-document.md")),
    };
    Map::from_iter([(field.to_owned(), document)])
}

/// What a card draws by itself. Tisty tells it over a document when no card there says it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Shows {
    Proposal,
}

#[cfg(feature = "contract")]
impl Shows {
    pub(crate) const ALL: [Self; 1] = [Self::Proposal];
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub id: String,
    pub title: String,
    pub root: Stands,
    /// The type of document it is over, with that root alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    pub entry: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ahead: Vec<Ahead>,
    #[serde(default, skip_serializing_if = "Panel::is_hidden")]
    pub panel: Panel,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hides: Vec<DocOption>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shows: Vec<Shows>,
    /// Its document opens to be read, until the card opens it for writing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reading: bool,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct SaidCard {
    id: String,
    title: String,
    root: String,
    #[serde(default)]
    #[cfg_attr(feature = "contract", schemars(extend("x-tisty-since" = "1.1")))]
    kind: Option<String>,
    entry: String,
    #[serde(default)]
    ahead: Vec<SaidAhead>,
    #[serde(default)]
    panel: Panel,
    #[serde(default)]
    hides: Vec<DocOption>,
    #[serde(default)]
    shows: Vec<Shows>,
    #[serde(default)]
    reading: bool,
}

impl SaidCard {
    fn kind(&self) -> Option<&str> {
        self.kind.as_deref()
    }

    fn stands(
        &self,
        plugin: &str,
        documents: &[DocumentType],
        permissions: &[Permission],
    ) -> Result<Stands, Refusal> {
        let wrong = |why| Err(bad(KIND, &self.id, why));
        let root = Stands::named(&self.root);
        let around = self.panel != Panel::default() || !self.hides.is_empty();
        let more = around || !self.shows.is_empty() || self.reading;
        match (root, self.kind()) {
            (Some(Stands::Type), None) => wrong("it says no type of document in kind"),
            (Some(Stands::Type), Some(kind)) => {
                let own = owner_of(kind) == Some(plugin);
                if !type_well_formed(kind) {
                    return wrong("its kind is not the name of a type");
                }
                if own && !documents.iter().any(|one| one.kind == kind) {
                    return wrong("it is over a type the plugin does not declare");
                }
                match more {
                    true => wrong("it changes more than its card over a type of document"),
                    false => Ok(Stands::Type),
                }
            }
            (_, Some(_)) => wrong("only a card whose root is type says a kind"),
            // Over the folders the person gives it, it shows whatever it may read, and nothing where it may not.
            (Some(Stands::Chosen), None) => match more {
                true => wrong("it changes more than its card in a folder of the person's"),
                false => Ok(Stands::Chosen),
            },
            _ => root_read(&self.root, permissions, KIND, &self.id).map(|_| Stands::Agents),
        }
    }
}

fn asked_ahead(
    said: Vec<SaidAhead>,
    permissions: &[Permission],
) -> Result<Vec<Ahead>, &'static str> {
    if said.iter().any(|one| !one.args.is_empty()) {
        return Err("it gives arguments to a call it asks ahead, and Tisty gives its document");
    }
    ahead::read(said, AHEAD, of_its_document, permissions)
}

pub(crate) fn read(
    said: Vec<SaidCard>,
    plugin: &str,
    documents: &[DocumentType],
    permissions: &[Permission],
) -> Result<Vec<Card>, Refusal> {
    let cards = keyed(said, KIND, MOST, |one| {
        let root = one.stands(plugin, documents, permissions)?;
        let kind = one.kind().map(str::to_owned);
        let title = title(one.title, KIND, &one.id)?;
        let entry = entry(one.entry, KIND, &one.id)?;
        let ahead = asked_ahead(one.ahead, permissions).map_err(|why| bad(KIND, &one.id, why))?;
        let card = Card {
            id: one.id.clone(),
            title,
            root,
            kind,
            entry,
            ahead,
            panel: one.panel,
            hides: one.hides,
            shows: one.shows,
            reading: one.reading,
        };
        Ok((one.id, card))
    })?;
    for (at, one) in cards.iter().enumerate() {
        let stands = |card: &Card| (card.root, card.kind.clone());
        if cards[..at].iter().any(|other| stands(other) == stands(one)) {
            let why = match one.root {
                Stands::Type => "its type already has a card",
                _ => "its folder already has a card",
            };
            return Err(bad(KIND, &one.id, why));
        }
    }
    Ok(cards)
}

pub fn may_show(record: &Installed) -> bool {
    crate::bridge::holds(record, PERMISSION)
}

#[cfg(test)]
#[path = "cards_test.rs"]
mod tests;
