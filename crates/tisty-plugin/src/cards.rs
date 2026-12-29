use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::Refusal;
use crate::ahead::{self, Ahead, Fits, SaidAhead, fits};
use crate::around::{DocOption, Panel};
use crate::calls::{Call, agents, docs, links};
use crate::contributes::{bad, entry, keyed, root_read, title};
use crate::manifest::Permission;
use crate::record::Installed;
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
];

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

fn asked_ahead(
    said: Vec<SaidAhead>,
    permissions: &[Permission],
) -> Result<Vec<Ahead>, &'static str> {
    if said.iter().any(|one| !one.args.is_empty()) {
        return Err("it gives arguments to a call it asks ahead, and Tisty gives its document");
    }
    let its_document = Map::from_iter([("id".to_string(), Value::from("a-document.md"))]);
    ahead::read(said, AHEAD, &its_document, permissions)
}

pub(crate) fn read(said: Vec<SaidCard>, permissions: &[Permission]) -> Result<Vec<Card>, Refusal> {
    let cards = keyed(said, KIND, MOST, |one| {
        // Over the folders the person gives it, it shows whatever it may read, and nothing where it may not.
        let root = match Stands::named(&one.root) {
            Some(Stands::Chosen) => {
                let around = one.panel != Panel::default() || !one.hides.is_empty();
                if around || !one.shows.is_empty() || one.reading {
                    return Err(bad(
                        KIND,
                        &one.id,
                        "it changes more than its card in a folder of the person's",
                    ));
                }
                Stands::Chosen
            }
            _ => {
                root_read(&one.root, permissions, KIND, &one.id)?;
                Stands::Agents
            }
        };
        let title = title(one.title, KIND, &one.id)?;
        let entry = entry(one.entry, KIND, &one.id)?;
        let ahead = asked_ahead(one.ahead, permissions).map_err(|why| bad(KIND, &one.id, why))?;
        let card = Card {
            id: one.id.clone(),
            title,
            root,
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
        if cards[..at].iter().any(|other| other.root == one.root) {
            return Err(bad(KIND, &one.id, "its folder already has a card"));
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
