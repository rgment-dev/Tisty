use serde::{Deserialize, Serialize};

use super::things::{LONGEST_PLACE, MadeBy, Settled, Thing, ThingRead};
use super::{Call, Line, Listed, Maybe, Text};
use crate::family::{Family, asks, narrowed, reads, writes};
use crate::permission::{Class, Narrowing};

pub const LONGEST_NAMED: usize = 100;
pub const LONGEST_AFTER: usize = LONGEST_PLACE;

const READ: &str = "history.read";
const KEEP: &str = "history.keep";
const RESTORE: &str = "history.restore";

pub const FAMILY: Family = Family {
    permissions: &[
        narrowed(READ, Class::Risky, Narrowing::OptionalFolder).ready(),
        narrowed(KEEP, Class::Minimal, Narrowing::OptionalFolder).ready(),
        narrowed(RESTORE, Class::Medium, Narrowing::OptionalFolder).ready(),
    ],
    doors: &[
        writes("history.keep", &[KEEP])
            .may(&[READ, "docs.private", "mirror.in"])
            .ready(),
        reads("history.list", &[READ])
            .may(&["docs.private", "mirror.in"])
            .ready(),
        asks("history.get", &[READ])
            .may(&["docs.private", "mirror.in"])
            .gives()
            .ready(),
        asks("history.compare", &[])
            .may(&[
                READ,
                "docs.read",
                "docs.private",
                "files.read",
                "mirror.in",
                "reviews.propose",
                "reviews.read",
            ])
            .gives()
            .ready(),
        asks("history.restore", &[RESTORE])
            .may(&[
                READ,
                "docs.private",
                "mirror.in",
                "mirror.out",
                "mirror.obeyed",
                "mirror.runnable",
            ])
            .ready(),
    ],
};

/// When to keep a version.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum KeepWhen {
    /// Now, and no more.
    Now,
    /// Each time the document changes, from now on. Not for a file: keep one now each time places.changed tells of its folder.
    Always,
    /// No longer each time it changes. The versions already kept stay.
    Never,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct HistoryKeep {
    /// The document, or the file of a place, to keep a version of, or one of its versions to give it a name.
    pub of: Thing,
    /// When. Left out, now.
    #[serde(default)]
    pub when: Maybe<KeepWhen>,
    /// What to call it, for the person to find it later. Only for now.
    #[serde(default)]
    pub name: Maybe<Line<LONGEST_NAMED>>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct HistoryList {
    /// The document, or the file of a place, to list the versions of.
    pub of: Thing,
    /// What next said, for the page that follows.
    #[serde(default)]
    pub after: Maybe<Text<LONGEST_AFTER>>,
}

/// One version.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct VersionCard {
    /// The document or the file with that version, to name it in the other calls.
    pub of: Thing,
    /// The name this plugin gave it, or null. Always null for a file.
    pub name: Option<String>,
    /// When it was kept, in UTC.
    pub at: String,
    /// How many bytes it holds, with each password and key as short as its mark.
    pub bytes: u64,
    /// Whether it is the first one of a file, which stays however many come after. False for a document.
    pub first: bool,
    /// Who wrote it, or null when Tisty does not know or something of it is covered. Always null for a file.
    /// Of a proposal the person approved, whoever proposed it. Another plugin is told of without its name.
    pub by: Option<MadeBy>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct HistoryGet {
    /// The document or the file, with the version.
    pub of: Thing,
    /// What next said, for the part that follows.
    #[serde(default)]
    pub after: Maybe<Text<LONGEST_AFTER>>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct HistoryCompare {
    /// What it was: a document, a file of a place, a version of one, something that waits or loose words.
    pub was: Thing,
    /// What it is, any of the same.
    pub now: Thing,
    /// What next said, for the part that follows.
    #[serde(default)]
    pub after: Maybe<Text<LONGEST_AFTER>>,
}

/// What became of some lines.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum LineChange {
    /// They say the same.
    Same,
    /// They are only in what it is.
    Added,
    /// They are only in what it was.
    Removed,
}

/// Some lines one after another that changed the same way.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct Difference {
    /// What became of them.
    pub change: LineChange,
    /// The lines.
    pub text: String,
    /// The number of the first one in what it was, from 1, or null when it is not there.
    pub was: Option<u32>,
    /// The number of the first one in what it is, from 1, or null when it is not there.
    pub now: Option<u32>,
}

/// How the two differ.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct Compared {
    /// Each run of lines, in order.
    pub items: Vec<Difference>,
    /// Whether how the lines end differs too, which no line shows.
    pub endings: bool,
    /// Whether what changed is longer than the lines told of it.
    pub cut: bool,
    /// How many passwords or keys are covered in them.
    pub veiled: u32,
    /// What to send back as after for the part that follows, or null when this is the last.
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct HistoryRestore {
    /// The document or the file, with the version to go back to.
    pub of: Thing,
}

impl Call for HistoryKeep {
    const NAME: &'static str = "history.keep";
    type Value = Settled;
}

impl Call for HistoryList {
    const NAME: &'static str = "history.list";
    type Value = Listed<VersionCard>;
}

impl Call for HistoryGet {
    const NAME: &'static str = "history.get";
    type Value = ThingRead;
}

impl Call for HistoryCompare {
    const NAME: &'static str = "history.compare";
    type Value = Compared;
}

impl Call for HistoryRestore {
    const NAME: &'static str = "history.restore";
    type Value = Settled;
}

#[cfg(feature = "contract")]
pub(super) mod told;
