use serde::{Deserialize, Serialize};

use super::things::{LONGEST_PLACE, MOST_THINGS, Opened, Outcome, Thing};
use super::{Call, Few, Id, Line, Listed, Maybe, Text};
use crate::family::{Family, asks, delicate, permission, reads, writes};
use crate::permission::Class;

pub const LONGEST_AGENT: usize = 64;
pub const LONGEST_SAID: usize = 100_000;
pub const LONGEST_OPTION: usize = 200;
pub const LONGEST_AFTER: usize = 200;

const OPEN: &str = "talks.open";
const SEND: &str = "talks.send";

pub const FAMILY: Family = Family {
    permissions: &[
        permission(OPEN, Class::Critical).reviewed(),
        delicate(SEND, Class::Critical).reviewed(),
    ],
    doors: &[
        asks("talks.check", &[OPEN]),
        asks("talks.open", &[OPEN]),
        reads("talks.list", &[OPEN]),
        writes("talks.fill", &[OPEN]),
        writes("talks.send", &[SEND]),
        reads("talks.get", &[OPEN]).may(&["secrets.pass"]),
        asks("talks.set", &[OPEN]),
        writes("talks.stop", &[OPEN]),
        writes("talks.close", &[OPEN]),
        asks("talks.handOff", &[OPEN]),
    ],
};

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TalksCheck {}

/// Whether an agent can be talked with now.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum AgentReady {
    /// It can.
    Ready,
    /// The person has to sign in to it first, in its own program: Tisty signs in to nothing. said tells how.
    SignedOut,
    /// Something it needs is not on this computer. said tells what.
    Lacking,
    /// Nobody knows until a conversation begins.
    Unsure,
}

/// What an agent takes.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum AgentTakes {
    /// To go on with an earlier conversation.
    Resume,
    /// To be opened in the terminal.
    HandOff,
    /// Images.
    Images,
}

/// An agent the person added to Tisty and lets the plugin talk with.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct TalkAgent {
    /// Its name for talks.open.
    pub agent: String,
    /// What it is called.
    pub name: String,
    /// Whether it can be talked with now.
    pub ready: AgentReady,
    /// What it takes.
    pub takes: Vec<AgentTakes>,
    /// Whether Tisty could tell that it asks before it does something. Without it, talks.send is refused.
    pub asks: bool,
    /// How it stands, in the person's language.
    pub said: String,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TalksOpen {
    /// The agent, as talks.check names it. Left out, the person picks.
    #[serde(default)]
    pub agent: Maybe<Text<LONGEST_AGENT>>,
    /// An earlier conversation to go on with, or the document that came out of one. Left out, a new one.
    #[serde(default)]
    pub resume: Maybe<Thing>,
    /// What it is about: a document, a task or a folder. Left out, nothing of Tisty.
    #[serde(default)]
    pub of: Maybe<Thing>,
    /// The place it may write in, as places.list names it. Left out, an empty folder of Tisty's.
    #[serde(default)]
    pub place: Maybe<Text<LONGEST_PLACE>>,
}

/// What came of opening a conversation.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct TalkOpened {
    /// How it ended.
    pub answer: Outcome,
    /// The conversation, or null when they said no.
    pub talk: Option<Id>,
}

/// What a conversation is doing.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum TalkState {
    /// The agent is at work.
    Working,
    /// The agent waits for the person to answer something in Tisty.
    Asking,
    /// It waits for the next message.
    Resting,
    /// It is closed.
    Closed,
}

/// A conversation.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct TalkCard {
    /// Its name for the other calls.
    pub talk: Id,
    /// What the agent is called.
    pub agent: String,
    /// What it is about, in a few words, or null.
    pub title: Option<String>,
    /// What it is about in Tisty, or null.
    pub of: Option<Thing>,
    /// What it is doing.
    pub state: TalkState,
    /// Whether Tisty can tell, now, that the agent asks before it does something. Without it, talks.send is refused.
    pub asks: bool,
    /// Whether it can be gone on with once closed.
    pub resumes: bool,
    /// When something was last said, in UTC.
    pub at: String,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TalksList {
    /// What next said, for the page that follows.
    #[serde(default)]
    pub after: Maybe<Text<LONGEST_AFTER>>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TalksFill {
    /// The conversation.
    pub talk: Id,
    /// The words to put in the field.
    pub text: Text<LONGEST_SAID>,
    /// What goes with them. Each shows in the field, and the person may take it off.
    #[serde(default)]
    pub things: Maybe<Few<Thing, MOST_THINGS>>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TalksSend {
    /// The conversation.
    pub talk: Id,
    /// The message.
    pub text: Text<LONGEST_SAID>,
    /// What goes with it.
    #[serde(default)]
    pub things: Maybe<Few<Thing, MOST_THINGS>>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TalksGet {
    /// The conversation.
    pub talk: Id,
    /// What next said, for the part that follows.
    #[serde(default)]
    pub after: Maybe<Text<LONGEST_AFTER>>,
}

/// What a tool of the agent does.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ToolDoes {
    /// Reads something.
    Read,
    /// Changes something.
    Change,
    /// Deletes something.
    Delete,
    /// Moves something.
    Move,
    /// Runs something.
    Run,
    /// Looks for something.
    Search,
    /// Something else.
    Other,
}

/// How something the agent began stands.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum TalkStep {
    /// Not begun.
    Pending,
    /// Under way.
    Running,
    /// Done.
    Done,
    /// It failed, or the person said no.
    Failed,
}

/// One file a tool changed.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct TalkDiff {
    /// Where, as the agent says it.
    pub path: String,
    /// What it said, or null when it is new.
    pub was: Option<String>,
    /// What it says now.
    pub now: String,
}

/// One step of the plan of the agent.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct TalkPlan {
    /// What it is.
    pub text: String,
    /// How it stands.
    pub step: TalkStep,
}

/// One piece of a conversation. A piece Tisty learns to tell apart later comes with another kind.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum TalkPiece {
    /// What the person or the plugin sent.
    Sent {
        /// Its id, the same each time.
        id: String,
        /// The words.
        text: String,
        /// Whether the plugin sent it with talks.send.
        mine: bool,
        /// How many things went with it.
        things: u32,
    },
    /// What was sent on an earlier day. The agent does not say whether the person or a plugin sent it.
    Earlier {
        /// Its id, the same each time.
        id: String,
        /// The words.
        text: String,
    },
    /// What the agent said.
    Said {
        /// Its id, the same each time.
        id: String,
        /// The words, in Markdown.
        text: String,
    },
    /// What the agent thought.
    Thought {
        /// Its id, the same each time.
        id: String,
        /// The words, in Markdown.
        text: String,
    },
    /// Something the agent did.
    Tool {
        /// Its id, the same each time.
        id: String,
        /// What it is, in the words of the agent.
        title: String,
        /// What it does.
        does: ToolDoes,
        /// How it stands.
        step: TalkStep,
        /// Where, as the agent says it.
        paths: Vec<String>,
        /// What it changed.
        diffs: Vec<TalkDiff>,
        /// What came out of it, or null.
        output: Option<String>,
    },
    /// What the agent means to do.
    Plan {
        /// Its id, the same each time.
        id: String,
        /// Each step.
        steps: Vec<TalkPlan>,
    },
    /// How much of what it can hold is taken.
    Usage {
        /// Its id, the same each time.
        id: String,
        /// How many tokens are taken.
        used: u64,
        /// How many fit.
        size: u64,
    },
    /// A command the agent offers.
    Command {
        /// Its id, the same each time.
        id: String,
        /// Its name.
        name: String,
        /// What it does.
        text: String,
    },
    /// Something Tisty tells of the conversation.
    Notice {
        /// Its id, the same each time.
        id: String,
        /// The words, in the person's language.
        text: String,
    },
    /// Something Tisty does not know what it is.
    Unknown {
        /// Its id, the same each time.
        id: String,
    },
}

/// Something the agent lets the person choose, as its model.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct TalkOption {
    /// Its name for talks.set.
    pub option: String,
    /// What it is called.
    pub title: String,
    /// What it is now.
    pub value: String,
    /// What it may be.
    pub values: Vec<TalkChoice>,
}

/// One thing an option may be.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct TalkChoice {
    /// What talks.set takes.
    pub value: String,
    /// What it is called.
    pub title: String,
}

/// What was said in a conversation.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct TalkRead {
    /// The conversation.
    pub talk: Id,
    /// What it is doing.
    pub state: TalkState,
    /// Whether Tisty can tell, now, that the agent asks before it does something. It may stop doing so midway.
    pub asks: bool,
    /// Each piece, in order. One that comes again with the same id takes the place of the one before.
    pub items: Vec<TalkPiece>,
    /// What can be chosen now.
    pub options: Vec<TalkOption>,
    /// How many passwords or keys are covered in it: those Tisty recognizes, never one written in another way.
    pub veiled: u32,
    /// What to send back as after for the part that follows, or null when this is the last.
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TalksSet {
    /// The conversation.
    pub talk: Id,
    /// Which option, as talks.get names it.
    pub option: Text<LONGEST_OPTION>,
    /// What it is to be, one of its values.
    pub value: Text<LONGEST_OPTION>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TalksStop {
    /// The conversation.
    pub talk: Id,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TalksClose {
    /// The conversation.
    pub talk: Id,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TalksHandOff {
    /// The agent, as talks.check names it. Left out, the person picks among those that take hand-off.
    #[serde(default)]
    pub agent: Maybe<Text<LONGEST_AGENT>>,
    /// What it is about: a document, a task or a folder. Left out, nothing of Tisty.
    #[serde(default)]
    pub of: Maybe<Thing>,
    /// What to leave written in the terminal, on one line. It is never sent: the person does it, or not.
    #[serde(default)]
    pub first_line: Maybe<Line<LONGEST_OPTION>>,
}

impl Call for TalksCheck {
    const NAME: &'static str = "talks.check";
    type Value = Listed<TalkAgent>;
}

impl Call for TalksOpen {
    const NAME: &'static str = "talks.open";
    type Value = TalkOpened;
}

impl Call for TalksList {
    const NAME: &'static str = "talks.list";
    type Value = Listed<TalkCard>;
}

impl Call for TalksFill {
    const NAME: &'static str = "talks.fill";
    type Value = Opened;
}

impl Call for TalksSend {
    const NAME: &'static str = "talks.send";
    type Value = Opened;
}

impl Call for TalksGet {
    const NAME: &'static str = "talks.get";
    type Value = TalkRead;
}

impl Call for TalksSet {
    const NAME: &'static str = "talks.set";
    type Value = Opened;
}

impl Call for TalksStop {
    const NAME: &'static str = "talks.stop";
    type Value = Opened;
}

impl Call for TalksClose {
    const NAME: &'static str = "talks.close";
    type Value = Opened;
}

impl Call for TalksHandOff {
    const NAME: &'static str = "talks.handOff";
    type Value = Opened;
}

#[cfg(feature = "contract")]
pub(super) mod told;

#[cfg(test)]
#[path = "talks_test.rs"]
mod tests;
