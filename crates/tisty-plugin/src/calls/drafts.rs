use serde::{Deserialize, Serialize};

use super::things::{Settled, Thing};
use super::{Call, Listed, Maybe, Text};
use crate::family::{Family, reads, writes};

pub const LONGEST_DRAFT: usize = 64;
pub const LONGEST_HELD: usize = 200_000;
pub const LONGEST_KIND: usize = 200;

// Whoever may write there: `docs.add` for what is not there yet, `docs.write` for the rest.
const WRITES: &[&str] = &["docs.add", "docs.write"];

pub const FAMILY: Family = Family {
    permissions: &[],
    doors: &[
        writes("drafts.hold", WRITES),
        reads("drafts.get", WRITES),
        writes("drafts.save", WRITES),
        writes("drafts.drop", WRITES),
    ],
};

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
    /// An entry that is not there yet.
    New {
        /// The type of document that takes it, or the document itself, as docs.addEntry takes them.
        kind: Text<LONGEST_KIND>,
    },
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DraftsHold {
    /// One already held, by its name, to go on with it. Left out, it is a new one.
    #[serde(default)]
    pub draft: Maybe<Text<LONGEST_DRAFT>>,
    /// Where it goes once it is saved.
    pub to: DraftFor,
    /// What is written so far, whole.
    pub text: String,
    /// The print of what was there when the person began to write. Of what is not there yet, none.
    #[serde(default)]
    pub print: Maybe<String>,
}

/// Whether what a draft was written over is still there.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum DraftState {
    /// It is, and says the same.
    Same,
    /// It is, and says something else by now. Saving puts both together.
    Changed,
    /// It is not there any more.
    Lost,
}

/// Something written and not saved yet.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct DraftCard {
    /// Its name for the other calls.
    pub draft: String,
    /// Where it goes once it is saved.
    pub to: DraftFor,
    /// What is written so far.
    pub text: String,
    /// When it was last held, in UTC.
    pub at: String,
    /// Whether what it was written over is still there.
    pub state: DraftState,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DraftsGet {
    /// The document. Left out, all the plugin holds.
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
