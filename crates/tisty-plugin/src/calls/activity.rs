use serde::{Deserialize, Serialize};

use super::things::{MOST_THINGS, MadeBy, Thing};
use super::{Call, Day, Few, Maybe};
use crate::family::{Family, narrowed, reads};
use crate::permission::{Class, Narrowing};

/// The most days told at once.
pub const MOST_DAYS: i64 = 366;
/// How many of the latest things are told of each.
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
    /// What to tell the activity of, fifty at most: documents, tasks and scripts of the plugin's own.
    #[cfg_attr(feature = "contract", schemars(length(min = 1)))]
    pub of: Few<Thing, MOST_THINGS>,
    /// From when, in the person's own time: a day, all of it, or a day and a time. Left out, thirty days back.
    #[serde(default)]
    pub from: Maybe<Day>,
    /// Until when: a day, all of it, or a day and a time, and what came at that very time is left out. Left out, now.
    #[serde(default)]
    pub to: Maybe<Day>,
}

/// What happened in one day.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ActivityDay {
    /// The day.
    pub day: String,
    /// How many times it changed, or null when that is not known: the day has not come, or it was not there yet or out of reach of the plugin.
    pub changes: Option<u32>,
    /// How many times it was read to be put to use, or null when that is not known: Tisty does not see who reads a thing like it, the person does not let it look, its text is not here yet, or the day is before since. Zero is that Tisty looked and nobody did.
    pub reads: Option<u32>,
    /// How many times it was called to run, also while the person had it off, or null when that is not known: it is not something that runs, its text is not here yet, or the day is before since. Zero is that nothing called it.
    pub runs: Option<u32>,
    /// How many of those did not end well. Null when runs is.
    pub failed: Option<u32>,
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

/// How a run ended.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum RunEnd {
    /// It ran to its end. The code says what it answered.
    Ran,
    /// It broke while it ran.
    Failed,
    /// It ran out of time.
    TimedOut,
    /// What called it did not wait for its end.
    Cut,
    /// It could not start.
    NotStarted,
    /// The person has not allowed it there.
    NotAllowed,
    /// It is no longer what the person allowed.
    Changed,
    /// The person had it off.
    Off,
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
    /// How it ended, when it was run, or null.
    pub ended: Option<RunEnd>,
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

/// One of the parts the score is made of.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ScorePart {
    /// What was seen, in the person's language.
    pub said: String,
    /// From 1 to 5 how well this part goes, or null when it is too soon to tell or there is nothing to tell it by.
    pub score: Option<u8>,
    /// What could make it better, in the person's language, or null when there is nothing to do.
    pub advice: Option<String>,
}

/// How well one of its versions went.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct VersionScore {
    /// The version, as history.list names it, or what it says now by the name it would have there.
    pub version: String,
    /// From 1 to 5, or null when it ran too little to tell.
    pub score: Option<u8>,
}

/// What happened to one thing.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct Activity {
    /// Since when its runs and its reads are counted, in UTC: thirty days at most, never before it was there or the plugin could read it, nor before the person set the count back. Null when neither is known.
    pub since: Option<String>,
    /// The names of the programs that may use it with Tisty seeing nothing of it. While there is one, no use counted is not proof of no use.
    pub unseen: Vec<String>,
    /// Each day asked for, one with nothing too. The first and the last hold only what came within the time asked for.
    pub days: Vec<ActivityDay>,
    /// The latest things that happened, the last first.
    pub latest: Vec<Deed>,
    /// Which agents are at it now. Only of a task.
    pub now: Vec<MadeBy>,
    /// What Tisty remarks of its runs since then, whatever days were asked for. Facts are in the rest.
    pub notes: Vec<ActivityNote>,
    /// From 1 to 5 how well it has gone since it last changed, whatever days were asked for, or null when it is too soon to tell or Tisty weighs nothing of it.
    pub score: Option<u8>,
    /// What that score is made of. They come before the score does, and empty when Tisty weighs nothing of it.
    pub parts: Vec<ScorePart>,
    /// How well each version that ran went, the latest first. Empty while a single one ran or the plugin may not read its history.
    pub versions: Vec<VersionScore>,
}

/// What happened to one of the things asked for.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ActivityItem {
    /// The thing, as it was asked for.
    pub of: Thing,
    /// What happened to it, or null when it is not there or the plugin may not know of it. The two are never told apart.
    pub activity: Option<Activity>,
}

/// What happened to each thing.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct Activities {
    /// One for each thing asked for, in the same order.
    pub items: Vec<ActivityItem>,
}

impl Call for ActivityGet {
    const NAME: &'static str = "activity.get";
    type Value = Activities;
}

#[cfg(feature = "contract")]
pub(super) mod told;
