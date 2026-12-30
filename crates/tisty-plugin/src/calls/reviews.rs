use serde::{Deserialize, Serialize};

use super::things::{MadeBy, Opened, Settled, Thing};
use super::{Call, Line, Listed, Maybe, Text};
use crate::family::{Family, asks, narrowed, reads, writes};
use crate::permission::{Class, Narrowing};

pub const LONGEST_REVIEW: usize = 64;
pub const LONGEST_WHY: usize = 200;
pub const LONGEST_PROPOSED: usize = 200_000;
pub const LONGEST_AFTER: usize = 200;

const READ: &str = "reviews.read";
const PROPOSE: &str = "reviews.propose";

pub const FAMILY: Family = Family {
    permissions: &[
        narrowed(READ, Class::Medium, Narrowing::OptionalFolder),
        narrowed(PROPOSE, Class::Minimal, Narrowing::OptionalFolder),
    ],
    doors: &[
        writes("reviews.propose", &[PROPOSE]),
        reads("reviews.list", &[READ]),
        asks("reviews.open", &[READ]),
        writes("reviews.drop", &[PROPOSE]),
    ],
};

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ReviewsPropose {
    /// What it is about: a document or an entry to change, or the folder for a new document. Left out, a new document with no folder.
    #[serde(default)]
    pub of: Maybe<Thing>,
    /// What it is to say, whole, in Markdown.
    pub text: Text<LONGEST_PROPOSED>,
    /// The print of what it said when the plugin read it. To change something it is needed.
    #[serde(default)]
    pub print: Maybe<String>,
    /// Why, on one line. The person reads it.
    #[serde(default)]
    pub why: Maybe<Line<LONGEST_WHY>>,
}

/// What waits for the person.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ReviewKind {
    /// Somebody proposes a change.
    Change,
    /// Somebody proposes something new.
    New,
    /// Both sides of a mirror changed.
    Clash,
    /// Something is about to leave Tisty.
    Leaving,
}

/// One thing that waits for the person to decide.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ReviewCard {
    /// Its name for the other calls.
    pub review: String,
    /// What waits.
    pub kind: ReviewKind,
    /// What it is about, or null when it is not there yet.
    pub of: Option<Thing>,
    /// Who it comes from.
    pub by: MadeBy,
    /// When it came, in UTC.
    pub at: String,
    /// What it is, in the person's language.
    pub said: String,
    /// Whether the plugin itself proposed it, so it may take it back.
    pub mine: bool,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ReviewsList {
    /// What it is about, or a folder for all in it. Left out, all.
    #[serde(default)]
    pub of: Maybe<Thing>,
    /// What next said, for the page that follows.
    #[serde(default)]
    pub after: Maybe<Text<LONGEST_AFTER>>,
}

/// What the window marks for the person to begin with. They decide.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ReviewLeaning {
    /// Take what is proposed, or what came from outside.
    Take,
    /// Leave it as it is in Tisty.
    Leave,
    /// Put both together.
    Merge,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ReviewsOpen {
    /// Which one, as reviews.list or a write names it.
    pub review: Text<LONGEST_REVIEW>,
    /// What to mark to begin with. Left out, nothing.
    #[serde(default)]
    pub suggest: Maybe<ReviewLeaning>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ReviewsDrop {
    /// Which one, as reviews.propose named it.
    pub review: Text<LONGEST_REVIEW>,
}

impl Call for ReviewsPropose {
    const NAME: &'static str = "reviews.propose";
    type Value = Settled;
}

impl Call for ReviewsList {
    const NAME: &'static str = "reviews.list";
    type Value = Listed<ReviewCard>;
}

impl Call for ReviewsOpen {
    const NAME: &'static str = "reviews.open";
    type Value = Opened;
}

impl Call for ReviewsDrop {
    const NAME: &'static str = "reviews.drop";
    type Value = Settled;
}

#[cfg(feature = "contract")]
pub(super) mod told;
