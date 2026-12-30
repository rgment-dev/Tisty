use serde::{Deserialize, Serialize};

use super::things::{MadeBy, Thing};
use super::{Call, Maybe, WholeDay};
use crate::family::{Family, narrowed, reads};
use crate::permission::{Class, Narrowing};

/// The most days told at once.
pub const MOST_DAYS: i64 = 366;
/// How many of the latest things are told.
pub const MOST_LATEST: usize = 50;

const READ: &str = "activity.read";

pub const FAMILY: Family = Family {
    permissions: &[narrowed(READ, Class::Medium, Narrowing::OptionalFolder).ready()],
    doors: &[reads("activity.get", &[READ])
        .may(&[
            "docs.read",
            "docs.private",
            "tasks.read",
            "tasks.journal",
            "history.read",
        ])
        .ready()],
};

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ActivityGet {
    /// What to tell the activity of: a document, a task or a script of the plugin's own.
    pub of: Thing,
    /// The first day, that day too. Left out, thirty days back.
    #[serde(default)]
    pub from: Maybe<WholeDay>,
    /// The last day, that day too. Left out, today.
    #[serde(default)]
    pub to: Maybe<WholeDay>,
}

/// What happened in one day.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ActivityDay {
    /// The day.
    pub day: String,
    /// How many times it changed.
    pub changes: u32,
    /// How many times an agent read it as one of its skills. Zero while the person does not let Tisty look at that.
    pub reads: u32,
    /// How many times it was called to run, as a hook or as a script, also while the person had it off.
    pub runs: u32,
    /// How many of those did not end well.
    pub failed: u32,
    /// How many words it had at the end of the day, or null when that is not known.
    pub words: Option<u32>,
}

/// What somebody did to it.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum DeedKind {
    /// Changed it.
    Changed,
    /// Read it.
    Read,
    /// Ran it.
    Ran,
}

/// One thing that happened.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Deed {
    /// What was done.
    pub kind: DeedKind,
    /// When, in UTC.
    pub at: String,
    /// Who did it.
    pub by: MadeBy,
    /// The version it left, as history.list names it, or null when it is not kept or the plugin may not read its history.
    pub version: Option<String>,
    /// The code it ended with, when it was run, or null.
    pub code: Option<i32>,
    /// How long it took, in milliseconds, when it was run, or null.
    pub took_ms: Option<u64>,
}

/// How a remark sounds.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum NoteTone {
    /// All is well.
    Good,
    /// Worth knowing.
    Plain,
    /// Worth a look.
    Warning,
}

/// A remark of Tisty's.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ActivityNote {
    /// The words, in the person's language.
    pub said: String,
    /// How it sounds.
    pub tone: NoteTone,
}

/// What happened to one thing.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct Activity {
    /// The thing.
    pub of: Thing,
    /// Each day asked for, one with nothing too.
    pub days: Vec<ActivityDay>,
    /// The latest things that happened, the last first.
    pub latest: Vec<Deed>,
    /// Which agents are at it now. Only of a task.
    pub now: Vec<MadeBy>,
    /// What Tisty remarks of it. Facts are in the rest.
    pub notes: Vec<ActivityNote>,
    /// From 1 to 5 how well it goes, or null when Tisty has nothing to say.
    pub score: Option<u8>,
}

impl Call for ActivityGet {
    const NAME: &'static str = "activity.get";
    type Value = Activity;
}

#[cfg(feature = "contract")]
pub(super) mod told;
