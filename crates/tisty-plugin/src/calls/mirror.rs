use serde::{Deserialize, Serialize};

use super::things::{Fields, Filter, Inside, LONGEST_PLACE, MOST_THINGS, Outcome, Settled, Thing};
use super::{Call, Few, Listed, Maybe, Text};
use crate::family::{Family, asks, delicate, hears, permission, reads, writes};
use crate::permission::Class;

pub const MOST_AT_ONCE: usize = 50;
pub const MOST_TO: usize = 20;
pub const LONGEST_MIRROR: usize = 64;
pub const LONGEST_AT: usize = 500;
pub const LONGEST_CUT: usize = 100;
pub const LONGEST_AFTER: usize = 200;
pub const LONGEST_SHAPED: usize = 900_000;
pub const SHAPED_WITHIN_MS: u64 = 10_000;

const IN: &str = "mirror.in";
const OUT: &str = "mirror.out";
const OBEYED: &str = "mirror.obeyed";
const RUNNABLE: &str = "mirror.runnable";
const ANY: &[&str] = &[IN, OUT, OBEYED, RUNNABLE];

pub const FAMILY: Family = Family {
    permissions: &[
        permission(IN, Class::Risky),
        permission(OUT, Class::Critical),
        delicate(OBEYED, Class::Critical),
        delicate(RUNNABLE, Class::Critical),
    ],
    doors: &[
        asks("mirror.set", ANY).may(&["secrets.pass"]),
        reads("mirror.list", ANY),
        asks("mirror.run", ANY),
        writes("mirror.pause", ANY),
        asks("mirror.drop", ANY),
        hears("mirror.shape", ANY),
    ],
};

/// Which way a mirror goes.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum MirrorWay {
    /// What is in Tisty goes to the files. It needs mirror.out.
    Out,
    /// What is in the files comes to Tisty. It needs mirror.in.
    In,
    /// Each side takes what changes in the other. It needs both.
    Both,
}

/// What a mirror keeps in step. Several things, or all that meet a filter: what meets it later joins by itself, and what no longer does leaves.
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(untagged, deny_unknown_fields)]
pub enum MirrorFrom {
    /// These things.
    Things {
        /// Each document, folder, own data or conversation. A conversation only comes in.
        things: Few<Thing, MOST_THINGS>,
        /// Whether they all go in one file, one after another. Only outwards.
        #[serde(default)]
        joined: Maybe<bool>,
    },
    /// Whatever meets a filter.
    Every {
        /// The filter.
        every: Filter,
        /// Whether they all go in one file, one after another. Only outwards.
        #[serde(default)]
        joined: Maybe<bool>,
    },
}

/// Which piece of a file.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum PartKind {
    /// What a key holds, in JSON, TOML or YAML.
    Key,
    /// One line.
    Line,
    /// What goes under a heading.
    Section,
    /// One item of a list, which Tisty marks as its own. It never touches those of the person.
    Item,
}

/// A piece of a file, when the rest of it is not the mirror's.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FilePart {
    /// Which piece.
    pub kind: PartKind,
    /// Where it is: the path of the key or of the list, with dots, the heading, or what the line starts with.
    pub at: Text<LONGEST_AT>,
}

/// Where a mirror keeps the files.
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MirrorTo {
    /// The place, as places.list names it.
    pub place: Text<LONGEST_PLACE>,
    /// The file in it. It may name the title of each thing and its fields, as {status}/{title}.md. Left out, each keeps its name.
    #[serde(default)]
    pub path: Maybe<Inside>,
    /// The piece of that file, when it is not all of it.
    #[serde(default)]
    pub part: Maybe<FilePart>,
    /// What the fields of a thing say for it to go here. Left out, all go.
    #[serde(default)]
    pub when: Maybe<Fields>,
}

/// Where a long file may be cut, so each piece is handed over whole.
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(untagged, deny_unknown_fields)]
pub enum MirrorCut {
    /// At the end of any line.
    Lines {
        /// Always true.
        lines: bool,
    },
    /// Where some words are, alone on a line.
    At {
        /// The words.
        separator: Text<LONGEST_CUT>,
    },
}

/// One mirror to keep.
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MirrorAsked {
    /// One the plugin already keeps, as mirror.list names it, to change it. Left out, it is a new one.
    #[serde(default)]
    pub mirror: Maybe<Text<LONGEST_MIRROR>>,
    /// What it keeps in step.
    pub from: MirrorFrom,
    /// Where, one or several.
    pub to: Few<MirrorTo, MOST_TO>,
    /// Which way it goes.
    pub way: MirrorWay,
    /// Whether the plugin turns the files into Markdown and back, with mirror.shape. Left out, Tisty does.
    #[serde(default)]
    pub shaped: Maybe<bool>,
    /// Where a long file may be cut. Only with shaped.
    #[serde(default)]
    pub cut: Maybe<MirrorCut>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MirrorSet {
    /// The mirrors, in one question to the person. All of them are kept, or none.
    pub mirrors: Few<MirrorAsked, MOST_AT_ONCE>,
    /// Whether only to tell what would change, with nothing asked and nothing written.
    #[serde(default)]
    pub r#try: Maybe<bool>,
}

/// What a mirror does to one file or one thing.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum MirrorDoes {
    /// Makes it.
    Create,
    /// Changes what it says.
    Change,
    /// Takes it as it is, with nothing written.
    Adopt,
    /// Takes it away, with a copy kept.
    Remove,
    /// Leaves it for the person to decide.
    Wait,
}

/// One change of a mirror.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct MirrorChange {
    /// What in Tisty, or null when it is not there yet.
    pub of: Option<Thing>,
    /// The file.
    pub to: Thing,
    /// What it does to it.
    pub does: MirrorDoes,
}

/// What came of asking for some mirrors.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct MirrorsSet {
    /// How it ended. Done too when it only tried.
    pub answer: Outcome,
    /// The names of the mirrors, in the order they were asked for. Empty when none is kept.
    pub mirrors: Vec<String>,
    /// What changed, or what would.
    pub changes: Vec<MirrorChange>,
    /// Whether more changes than are told.
    pub more: bool,
}

/// How something stands in a mirror.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum MirrorState {
    /// Both sides say the same.
    InStep,
    /// The person paused it.
    Paused,
    /// Tisty has not written it yet.
    ToWrite,
    /// It waits for the person's yes.
    Waiting,
    /// The file changed.
    ChangedOutside,
    /// Both sides changed.
    ChangedBoth,
    /// The file is not there.
    Missing,
    /// Its place is not on this computer.
    NoPlace,
    /// It cannot be done.
    Cannot,
}

/// What else holds a piece of a file.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum PartAgainst {
    /// It was there, and is not the mirror's.
    Foreign,
    /// It is there more than once.
    Repeated,
    /// Another one takes its place.
    Covered,
    /// It would take the place of another one.
    Covers,
}

/// What can be done with something in a mirror.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum MirrorMay {
    /// Bring it up to date, with mirror.run.
    Run,
    /// Pause it or go on, with mirror.pause.
    Pause,
    /// Let the person decide, with reviews.open.
    Review,
    /// Ask where it goes here, with places.ask.
    Place,
    /// Undo it, with mirror.drop.
    Drop,
}

/// One of the files a thing is kept in.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct MirrorEnd {
    /// The file.
    pub to: Thing,
    /// The piece of it, or null when it is all of it.
    pub part: Option<FilePart>,
    /// How it stands.
    pub state: MirrorState,
    /// What else holds that piece, or null.
    pub against: Option<PartAgainst>,
    /// How it stands and why, in the person's language.
    pub said: String,
}

/// One thing a mirror keeps in step.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct MirrorCard {
    /// The name of the mirror.
    pub mirror: String,
    /// What it keeps, or null when it is only outside.
    pub of: Option<Thing>,
    /// Which way it goes.
    pub way: MirrorWay,
    /// The worst of how its files stand.
    pub state: MirrorState,
    /// How it stands and why, in the person's language.
    pub said: String,
    /// What can be done.
    pub may: Vec<MirrorMay>,
    /// What reviews.open takes to show it, or null when nothing waits.
    pub review: Option<String>,
    /// Each file it is kept in.
    pub ends: Vec<MirrorEnd>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MirrorList {
    /// One mirror, by its name. Left out, all the plugin keeps.
    #[serde(default)]
    pub mirror: Maybe<Text<LONGEST_MIRROR>>,
    /// One thing, or a folder for all in it. Left out, all.
    #[serde(default)]
    pub of: Maybe<Thing>,
    /// What next said, for the page that follows.
    #[serde(default)]
    pub after: Maybe<Text<LONGEST_AFTER>>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MirrorRun {
    /// One mirror, by its name. Left out, all the plugin keeps.
    #[serde(default)]
    pub mirror: Maybe<Text<LONGEST_MIRROR>>,
    /// One thing alone. Left out, all.
    #[serde(default)]
    pub of: Maybe<Thing>,
}

/// What a round of the mirrors did.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct MirrorRan {
    /// Waiting when something is left for the person to decide.
    pub answer: Outcome,
    /// What changed.
    pub changes: Vec<MirrorChange>,
    /// Whether more changed than is told.
    pub more: bool,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MirrorPause {
    /// One mirror, by its name. Left out, all the plugin keeps.
    #[serde(default)]
    pub mirror: Maybe<Text<LONGEST_MIRROR>>,
    /// True to pause, false to go on. On this computer alone.
    pub paused: bool,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MirrorDrop {
    /// The mirror, by its name.
    pub mirror: Text<LONGEST_MIRROR>,
    /// Whether to take its files away too, which Tisty asks the person and keeps a copy of. Left out, they stay as they are.
    #[serde(default)]
    pub remove: Maybe<bool>,
}

/// What a piece is to be turned into.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ShapeInto {
    /// What a file says, into Markdown.
    Markdown,
    /// What Tisty holds, into what the file says.
    File,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MirrorShape {
    /// The name of the mirror.
    pub mirror: String,
    /// What it is a piece of.
    pub of: Thing,
    /// The piece, never cut but where the mirror said.
    pub text: String,
    /// What to turn it into.
    pub into: ShapeInto,
}

/// One document a piece turns into.
#[derive(Debug, Serialize, PartialEq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ShapedOne {
    /// What tells it apart from the others of the same file, the same each time. Null when the file is only one.
    pub key: Option<String>,
    /// What it says.
    pub text: String,
    /// What its fields say, on top of those the text writes.
    pub fields: Fields,
}

/// What a piece turned into.
#[derive(Debug, Serialize, PartialEq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct Shaped {
    /// Each one, in order. Those with the same key are put together. Into a file, one alone.
    pub items: Vec<ShapedOne>,
}

impl Call for MirrorSet {
    const NAME: &'static str = "mirror.set";
    type Value = MirrorsSet;
}

impl Call for MirrorList {
    const NAME: &'static str = "mirror.list";
    type Value = Listed<MirrorCard>;
}

impl Call for MirrorRun {
    const NAME: &'static str = "mirror.run";
    type Value = MirrorRan;
}

impl Call for MirrorPause {
    const NAME: &'static str = "mirror.pause";
    type Value = Settled;
}

impl Call for MirrorDrop {
    const NAME: &'static str = "mirror.drop";
    type Value = Settled;
}

impl Call for MirrorShape {
    const NAME: &'static str = "mirror.shape";
    type Value = Shaped;
}

#[cfg(feature = "contract")]
pub(super) mod told;
