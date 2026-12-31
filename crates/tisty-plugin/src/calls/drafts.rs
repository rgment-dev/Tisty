use serde::de::Deserializer;
use serde::{Deserialize, Serialize};

use super::docs::{LONGEST_DOC_ID, LONGEST_NAME};
use super::things::{Settled, Thing};
use super::{Call, Listed, Maybe, Text};
use crate::family::{Family, reads, writes};

pub const LONGEST_DRAFT: usize = 64;
pub const LONGEST_HELD: usize = 200_000;
pub const LONGEST_KIND: usize = 200;

// Any of them opens the call. Whoever answers looks at the one of that place: `docs.add` for what is not there yet,
// `blocks.write` for a block and `docs.write` for the rest.
const WRITES: &[&str] = &["docs.add", "docs.write", "blocks.write"];
// What is typed in a block is kept for whoever may only show it.
const HOLDS: &[&str] = &["docs.add", "docs.write", "blocks.write", "ui.blocks"];

pub const FAMILY: Family = Family {
    permissions: &[],
    doors: &[
        writes("drafts.hold", HOLDS).ready(),
        reads("drafts.get", HOLDS).ready(),
        writes("drafts.save", WRITES).ready(),
        writes("drafts.drop", HOLDS).ready(),
    ],
};

/// The block a window of the plugin has open.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum TheBlock {
    /// The one of the window that asks.
    Open,
}

/// Where a draft goes once it is saved.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(untagged, deny_unknown_fields)]
pub enum DraftFor {
    /// A document or an entry that is there.
    Of {
        /// The document, or the entry.
        of: Thing,
    },
    /// The block this window has open. Only that window is given it.
    Block {
        /// Which one.
        block: TheBlock,
    },
    /// An entry that is not there yet, in a document that is.
    Into {
        /// The id of the document that takes it, as docs.addEntry takes it in place of kind. It goes in no other: once that one is gone, it waits. Only one whose entries are notes takes it: a section needs a heading, and a day its date.
        doc: Text<LONGEST_DOC_ID>,
    },
    /// An entry that is not there yet, in the document of a type.
    New {
        /// The type of document that takes it, as docs.addEntry takes it. Which one, when there are several, Tisty says.
        kind: Text<LONGEST_KIND>,
        /// How to name the document that takes it, if there is none yet, as docs.addEntry takes it.
        #[serde(
            default,
            deserialize_with = "said",
            skip_serializing_if = "Option::is_none"
        )]
        #[cfg_attr(feature = "contract", schemars(with = "Text<LONGEST_NAME>"))]
        title: Option<Text<LONGEST_NAME>>,
        /// Whether it is a short note and not words, as docs.addEntry takes it.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        note: bool,
    },
}

/// Left out is nothing said; null is refused, as in any other argument.
fn said<'de, D: Deserializer<'de>, T: Deserialize<'de>>(from: D) -> Result<Option<T>, D::Error> {
    T::deserialize(from).map(Some)
}

/// What Tisty does by itself with what is held once its page closes.
#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum WhenClosed {
    /// It is saved when it goes in cleanly, and kept when it does not. Of a block, without blocks.write, it is as ask.
    #[default]
    Save,
    /// It is kept, and nobody is asked.
    Keep,
    /// It is kept, and the window of a block asks the person before it closes over it.
    Ask,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DraftsHold {
    /// One already held, by its name, to go on with it. Left out, it is a new one.
    #[serde(default)]
    pub draft: Maybe<Text<LONGEST_DRAFT>>,
    /// Where it goes once it is saved.
    pub to: DraftFor,
    /// What is written so far, whole.
    pub text: String,
    /// The print of the last text this page took: of what was there when the person began to write, or of a draft it goes on with. Of an entry, its own or the one of its document. Typing does not change it. Of what is not there yet, none.
    #[serde(default)]
    pub print: Maybe<String>,
    /// What was there when the person began to write, whole, instead of its print, for who kept the words and not the print.
    #[serde(default)]
    pub was: Maybe<String>,
    /// What Tisty does with it once this page closes. Left out, save. With several pages, the most careful of what they said.
    #[serde(default)]
    pub when_closed: Maybe<WhenClosed>,
    /// True when half of these words and half of others would mean nothing, as in a drawing or a table of data: Tisty never puts them together with what somebody else wrote. They are saved while their place says what it did, and wait once it does not. Once a page says so, it holds for that draft. A block is always so.
    #[serde(default)]
    pub whole: bool,
}

/// Whether what a draft was written over is still there.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum DraftState {
    /// It is, and says the same.
    Same,
    /// It is, and says something else by now. Saving puts both together, or waits if the draft is whole.
    Changed,
    /// It is not there any more.
    Lost,
}

/// Something written and not saved yet.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct DraftCard {
    /// Its name for the other calls.
    pub draft: String,
    /// Where it goes once it is saved.
    pub to: DraftFor,
    /// What is written so far. Another page may have written part of it.
    pub text: String,
    /// Names that text. A page that takes it sends this from then on; one that does not goes on with the one it had.
    pub print: String,
    /// When it was last held, in UTC.
    pub at: String,
    /// Whether what it was written over is still there.
    pub state: DraftState,
    /// What Tisty does with it once its page closes.
    pub when_closed: WhenClosed,
    /// Whether Tisty never puts it together with what somebody else wrote.
    pub whole: bool,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DraftsGet {
    /// The document, for all that is held of it, of what is in it and of what is to go in it, or one entry, for that one alone. Left out, all the plugin holds.
    #[serde(default)]
    pub of: Maybe<Thing>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DraftsSave {
    /// Which one, as drafts.hold named it.
    pub draft: Text<LONGEST_DRAFT>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DraftsDrop {
    /// Which one, as drafts.hold named it.
    pub draft: Text<LONGEST_DRAFT>,
}

impl Call for DraftsHold {
    const NAME: &'static str = "drafts.hold";
    type Value = DraftCard;
}

impl Call for DraftsGet {
    const NAME: &'static str = "drafts.get";
    type Value = Listed<DraftCard>;
}

impl Call for DraftsSave {
    const NAME: &'static str = "drafts.save";
    type Value = Settled;
}

impl Call for DraftsDrop {
    const NAME: &'static str = "drafts.drop";
    type Value = Settled;
}

#[cfg(feature = "contract")]
pub(super) mod told;
