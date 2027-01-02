use serde::{Deserialize, Serialize};

use super::things::{FieldsRead, MadeBy, Outcome, Settled, Thing};
use super::{Call, Few, Line, Listed, Maybe, Text, Words};
use crate::family::{Family, asks, narrowed, reads, writes};
use crate::permission::{Class, Narrowing};

pub const LONGEST_REVIEW: usize = 64;
pub const LONGEST_WHY: usize = 200;
pub const LONGEST_PROPOSED: usize = 200_000;
pub const LONGEST_AFTER: usize = 200;
pub const MOST_REVIEW_KINDS: usize = 3;

const READ: &str = "reviews.read";
const PROPOSE: &str = "reviews.propose";

pub const FAMILY: Family = Family {
    permissions: &[
        narrowed(READ, Class::Medium, Narrowing::OptionalFolder).ready(),
        narrowed(PROPOSE, Class::Minimal, Narrowing::OptionalFolder).ready(),
    ],
    doors: &[
        writes("reviews.propose", &[PROPOSE])
            .may(&["docs.read"])
            .ready(),
        reads("reviews.list", &[PROPOSE, READ])
            .may(&[
                "docs.read",
                "history.read",
                "mirror.in",
                "mirror.out",
                "files.read",
            ])
            .ready(),
        asks("reviews.open", &[PROPOSE, READ, "mirror.in", "mirror.out"])
            .may(&["docs.read"])
            .ready(),
        reads("reviews.outcome", &[PROPOSE]).ready(),
        writes("reviews.drop", &[PROPOSE]).ready(),
    ],
};

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ReviewsPropose {
    /// What it is about: a document to change, or the folder for a new document. Left out, a new document with no folder.
    #[serde(default)]
    pub of: Maybe<Thing>,
    /// What it is to say, whole, in Markdown.
    pub text: Words<LONGEST_PROPOSED>,
    /// The print of what it said when the plugin read it. To change something it is needed, and for something new it is refused. Only a plugin that may read it is told when it says something else by now.
    #[serde(default)]
    pub print: Maybe<String>,
    /// Why, on one line. The person reads it.
    #[serde(default)]
    pub why: Maybe<Line<LONGEST_WHY>>,
}

/// What waits for the person.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ReviewKind {
    /// Somebody proposes a change.
    Change,
    /// Somebody proposes something new.
    New,
    /// What is in Tisty and its file in a mirror of the plugin say something else, and the person chooses.
    Clash,
    /// Something is about to leave Tisty.
    #[serde(skip_deserializing)]
    #[cfg_attr(feature = "contract", schemars(skip))]
    Leaving,
}

/// Which computer something was written on.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ReviewComputer {
    /// The one the plugin runs on.
    This,
    /// Another one of the person.
    Another,
}

/// Something in the words that wait for the person to look at with care. It is no verdict, and a word in a script may give one by mistake.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ReviewSign {
    /// They hold a password or a key that Tisty knows as such.
    Secret,
    /// They run what they download.
    Fetched,
    /// Their code reaches the network.
    Network,
    /// Their code reads credentials.
    Credentials,
}

/// One thing that waits for the person to decide.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ReviewCard {
    /// Its name for the other calls.
    pub review: String,
    /// What waits.
    pub kind: ReviewKind,
    /// What the document is or would be, as docs.list says it in kind. Null for one the plugin may not read.
    pub doc_kind: Option<String>,
    /// What it is about, or null when it is not there yet.
    pub of: Option<Thing>,
    /// Who it comes from. Another plugin is told of without its name.
    pub by: MadeBy,
    /// Which computer it was written on, or null when Tisty does not know, as for the file of a clash.
    pub computer: Option<ReviewComputer>,
    /// When it came, in UTC. For a clash, when the last of the two sides changed.
    pub at: String,
    /// What it is, in the person's language.
    pub said: String,
    /// What it would be called, by the words that wait, or null when they give no title.
    pub title: Option<String>,
    /// Names the words that wait, for reviews.open to show those very ones.
    pub print: String,
    /// Why, as who proposed it told the person, or null.
    pub why: Option<String>,
    /// What the person should know before they decide, as that the document changed since. One line each, in their language.
    pub notes: Vec<String>,
    /// Whether the plugin itself proposed it, so it may take it back.
    pub mine: bool,
    /// For a clash, the plugin's own mirror it waits in, by the name the plugin gave it. Null for the others.
    pub mirror: Option<String>,
    /// For a clash, the place its file is in, by the name the plugin gave it. Null for the others.
    pub place: Option<String>,
    /// What docs.get would give as fields of the words that wait. Null when they have none, when it was not asked for, when the plugin may not read those words, or when what waits is not a whole document.
    pub fields: Option<FieldsRead>,
    /// What docs.get would give as wordsFields of the words that wait, or null.
    pub words_fields: Option<FieldsRead>,
    /// For a change, what it was proposed over, for history.compare to take: the document while it still says that, or the version that said it. Null when that is not kept, when the plugin may not read it, or for anything else.
    pub before: Option<Thing>,
    /// What to look at with care in the words that wait: only what the change brings where before says what there was, and otherwise all. In a document, what reaches the network or reads credentials is looked for in its blocks of code alone. Empty when nothing was found, and null when Tisty cannot tell the plugin, as when it may not read those words.
    pub signs: Option<Vec<ReviewSign>>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ReviewsList {
    /// The document it is about, or a folder for all in it. Left out, all.
    #[serde(default)]
    pub of: Maybe<Thing>,
    /// Only these. Left out, all.
    #[serde(default)]
    pub kinds: Maybe<Few<ReviewKind, MOST_REVIEW_KINDS>>,
    /// Whether each comes with what the headers of the words that wait say. Left out, without it.
    #[serde(default)]
    pub fields: Maybe<bool>,
    /// What next said, for the page that follows.
    #[serde(default)]
    pub after: Maybe<Text<LONGEST_AFTER>>,
}

/// What the window marks for the person to begin with. They decide.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ReviewLeaning {
    /// Take what is proposed.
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
    /// Which one, as reviews.list, mirror.list or a write names it.
    pub review: Text<LONGEST_REVIEW>,
    /// The print of the words the plugin saw waiting. When others wait there by now, it is refused and not opened.
    #[serde(default)]
    pub print: Maybe<String>,
    /// What to mark to begin with. Left out, nothing, and so it is where what waits gives no such choice.
    #[serde(default)]
    pub suggest: Maybe<ReviewLeaning>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ReviewsDrop {
    /// Which one, as reviews.propose named it, or a write of the plugin that waits.
    pub review: Text<LONGEST_REVIEW>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ReviewsOutcome {
    /// Which one, as reviews.propose named it, or a write of the plugin that waits.
    pub review: Text<LONGEST_REVIEW>,
}

/// How something the plugin proposed ended.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ReviewOutcome {
    /// Done when the person took it, declined when they left it, and waiting until they decide.
    pub answer: Outcome,
    /// The document made from it, when it proposed a new one and the plugin may read it.
    pub things: Vec<Thing>,
}

/// How opening the window ended.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ReviewOpened {
    /// Done once it was opened, whatever they chose there.
    pub answer: Outcome,
    /// The document made there, when it was a new one some plugin or agent proposed and this one may read it.
    pub things: Vec<Thing>,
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
    type Value = ReviewOpened;
}

impl Call for ReviewsOutcome {
    const NAME: &'static str = "reviews.outcome";
    type Value = ReviewOutcome;
}

impl Call for ReviewsDrop {
    const NAME: &'static str = "reviews.drop";
    type Value = Settled;
}

#[cfg(feature = "contract")]
pub(super) mod told;
