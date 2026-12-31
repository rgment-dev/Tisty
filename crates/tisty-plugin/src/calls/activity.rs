use serde::{Deserialize, Serialize};

use super::things::{MOST_THINGS, MadeBy, Maker, Thing};
use super::{Call, Day, Few, Maybe};
use crate::family::{Family, narrowed, reads};
use crate::permission::{Class, Narrowing};

/// The most days told at once.
pub const MOST_DAYS: i64 = 366;
/// The most days told in one call, those of every thing it asks for.
pub const MOST_DAYS_IN_ALL: i64 = 1_550;
/// How many of the latest things are told of each.
pub const MOST_LATEST: usize = 50;
/// How many when more things than these are asked for, so the answer never outgrows what a page may be sent.
pub const FEW_THINGS: usize = 20;
pub const FEWER_LATEST: usize = 20;
pub const MOST_SLOWEST: usize = 5;
/// The most rows of a list that puts together what happened, and of the versions.
pub const MOST_SHARES: usize = 10;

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
            "platform.wsl",
        ])
        // Nothing says when something runs or is read.
        .outside()
        .ready()],
};

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActivityGet {
    /// What to tell the activity of, fifty at most: documents, tasks and scripts of the plugin's own. As many things as asked for times as many days cannot be over 1550, which is fifty for the thirty days it goes back by itself and today.
    #[cfg_attr(feature = "contract", schemars(length(min = 1)))]
    pub of: Few<Thing, MOST_THINGS>,
    /// From when, in the person's own time: a day, all of it, or a day and a time. Left out, thirty days back.
    #[serde(default)]
    pub from: Maybe<Day>,
    /// Until when: a day, all of it, or a day and a time, and what came at that very time is left out. Left out, now.
    #[serde(default)]
    pub to: Maybe<Day>,
    /// From when to count its runs, its score, its parts, its notes and its versions, instead of from when the person set the count back: a day, all of it, or a day and a time, in the person's own time. The days told are still those of from and to. One before what may be known counts as what may be known, and one still to come counts as now. Left out, what the person set.
    #[serde(default)]
    pub count_from: Maybe<Day>,
}

/// What happened in one day.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ActivityDay {
    /// The day.
    pub day: String,
    /// How many times it changed, or null when that is not known: the day has not come, it was not there yet or was out of reach of the plugin, or it is a script. What was written in the journal of a task counts only for who holds tasks.journal.
    pub changes: Option<u32>,
    /// How many times it was read to be put to use, or null when that is not known: Tisty does not see who reads a thing like it, the person does not let it look, its text is not here yet, the day is before since, or something out of reach has its name, or may have had it that day, since reads are kept by name. Reads under a name count from the day after it was given that name, and that day is null. Each /name the person wrote counts, even when what ran was something else with that name. Zero is that Tisty looked and nobody did.
    pub reads: Option<u32>,
    /// How many times it was called to run, also while the person had it off, or null when that is not known: it is not something that runs, its text is not here yet, the day is before since, or something out of reach has its name, or may have had it that day. Calls are kept by name, and are told of the first that has it. Zero is that nothing called it.
    pub runs: Option<u32>,
    /// How many of those did not end well: every end but ran, not-allowed and off, and for a script a code other than zero too, unless its author wrote what to answer to that code or Tisty did not note whether they had. Null when runs is.
    pub failed: Option<u32>,
    /// How many of those stopped what called it, or null when runs is or none of them says it. A run of a script says it only when it gave an answer its author wrote, which tells whether it stops the caller.
    pub stopped: Option<u32>,
    /// How long all of them took, in milliseconds, or null when runs is.
    pub took_ms: Option<u64>,
    /// How many words it had at the end of the day, or null when that is not known: it was not there yet or was out of reach of the plugin, its text of then is not kept, or it is not a document.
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
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord)]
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
    /// What it is written for is not on this computer.
    NoInterpreter,
    /// The Linux distro it runs in could not be read.
    NoDistro,
    /// It is not set up on this computer.
    NotSetUp,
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
    /// The version it left, as history.list names it, or null when it is not kept, something of it is covered or the plugin may not read its history.
    pub version: Option<String>,
    /// How it ended, when it was run, or null.
    pub ended: Option<RunEnd>,
    /// The code it ended with, when it was run, or null.
    pub code: Option<i32>,
    /// How long it took, in milliseconds, when it was run, or null.
    pub took_ms: Option<u64>,
    /// What it was called for, by the name the caller gives it, when it was run and that was said, or null.
    pub about: Option<String>,
    /// Whether it stopped what called it, when it was run, or null when nothing says it. A run of a script says it only when it gave an answer its author wrote.
    pub stopped: Option<bool>,
}

/// What its runs or its reads that have something in common add up to.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ActivityShare {
    /// What they have in common, or null when nothing said it.
    pub name: Option<String>,
    /// What kind of hand it was, in who, or null in the other lists.
    pub kind: Option<Maker>,
    /// How many there were.
    pub times: u32,
    /// How many of them stopped what called it, or null when they are reads or none of them says it.
    pub stopped: Option<u32>,
    /// How long they took in all, in milliseconds.
    pub took_ms: u64,
}

/// How many runs ended the same way.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct EndShare {
    /// How they ended.
    pub ended: RunEnd,
    /// How many did.
    pub times: u32,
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
    /// What it looks at, in the person's language.
    pub name: String,
    /// What was seen, in the person's language.
    pub said: String,
    /// From 1 to 5 how well this part goes, or null when it is too soon to tell or there is nothing to tell it by.
    pub score: Option<u8>,
    /// What could make it better, in the person's language, or null when there is nothing to do.
    pub advice: Option<String>,
}

/// How one of its versions went.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct RunVersion {
    /// The version, as history.list names it, or what it says now by the name it would have there.
    pub version: String,
    /// When it first ran, in UTC, since countFrom or else since the person set the count back if they did, whatever days were asked for.
    pub since: String,
    /// How many times it ran since then.
    pub runs: u32,
    /// From 1 to 5, that of the latest text that ran enough where several read the same once covered, or null when it ran too little to tell.
    pub score: Option<u8>,
}

/// What happened to one thing.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    /// Since when its runs and its reads are counted, in UTC: thirty days at most, never before it was there or the plugin could read it, nor before the day after something out of reach last had its name, nor, for its runs, before countFrom, or before the person set the count back when neither that nor from was sent. Null when neither is known.
    pub since: Option<String>,
    /// The names of the programs that may use it with Tisty seeing nothing of it. While there is one, no use counted is not proof of no use.
    pub unseen: Vec<String>,
    /// Each day asked for, one with nothing too. The first and the last hold only what came within the time asked for.
    pub days: Vec<ActivityDay>,
    /// The latest things that happened in the time asked for, the last first: fifty at most, or twenty when more than twenty things were asked for.
    pub latest: Vec<Deed>,
    /// The runs that took longest in the time asked for, five at most.
    pub slowest: Vec<Deed>,
    /// How long half of its runs take at most, in milliseconds, or null with fewer than five timed. It looks at the runs of the time asked for, of the version that ran last in it, and the latest weigh the most.
    pub typical_ms: Option<u64>,
    /// How long the slow ones take, in milliseconds: nine in ten take that at most. Reckoned the same way, or null with fewer than ten timed.
    pub slow_ms: Option<u64>,
    /// How many runs of the time asked for ended each way.
    pub ends: Vec<EndShare>,
    /// Who ran it or read it in the time asked for, whoever did it most first, ten at most.
    pub who: Vec<ActivityShare>,
    /// What it was called for, the same way.
    pub about: Vec<ActivityShare>,
    /// Where it ran, the same way: the name of each Linux distro, and null for this computer itself. Empty without platform.wsl.
    pub places: Vec<ActivityShare>,
    /// Which agents are at it now. Only of a task.
    pub now: Vec<MadeBy>,
    /// What Tisty remarks of it, whatever days were asked for: how its runs go, what is worth a look in its text, and what is left before it has a score. Facts are in the rest.
    pub notes: Vec<ActivityNote>,
    /// From 1 to 5 how well it has gone since it last changed, whatever days were asked for, or null when it is too soon to tell or Tisty weighs nothing of it.
    pub score: Option<u8>,
    /// What that score is made of. They come before the score does, and empty when Tisty weighs nothing of it.
    pub parts: Vec<ScorePart>,
    /// How each version that ran went, the latest first, ten at most. Empty when the plugin may not read its history.
    pub versions: Vec<RunVersion>,
}

/// What happened to one of the things asked for.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ActivityItem {
    /// The thing, as it was asked for.
    pub of: Thing,
    /// What happened to it, or null when it is not there or the plugin may not know of it, also for want of the permission to read things like it. They are never told apart. The call is refused for what is lacking only when it is lacking for everything asked for.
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
