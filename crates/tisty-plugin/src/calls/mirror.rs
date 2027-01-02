use serde::{Deserialize, Serialize};

use super::things::{
    Fields, FileName, Filter, Inside, LONGEST_FIELD, LONGEST_PLACE, MOST_THINGS, Outcome, Settled,
    Thing,
};
use super::{Call, Few, Listed, Maybe, Sought, Text};
use crate::family::{Exit, Family, asks, delicate, hears, narrowed, reads, writes};
use crate::permission::{Class, Narrowing};

pub mod aside;

pub const MOST_AT_ONCE: usize = 50;
pub const MOST_TO: usize = 20;
pub const LONGEST_MIRROR: usize = 64;
pub const LONGEST_AT: usize = 500;
pub const LONGEST_CUT: usize = 100;
pub const LONGEST_AFTER: usize = 200;
pub const MOST_CALLS: usize = 8;
pub const LONGEST_CALLED: usize = 64;
pub const LONGEST_HEAD: usize = 4_000;
pub const LONGEST_MARK: usize = 40;
pub const LONGEST_SHAPED: usize = 900_000;
pub const MOST_SHAPED: usize = 500;
pub const LONGEST_SHAPED_KEY: usize = 200;
pub const SHAPED_WITHIN_MS: u64 = 10_000;

const IN: &str = "mirror.in";
const OUT: &str = "mirror.out";
const OBEYED: &str = "mirror.obeyed";
const RUNNABLE: &str = "mirror.runnable";
const FILES: &str = "files.read";
const DOCS: &str = "docs.read";
const ANY: &[&str] = &[IN, OUT, OBEYED, RUNNABLE];
const BY_PIECES: &[&str] = &[OBEYED, RUNNABLE];

pub const FAMILY: Family = Family {
    permissions: &[
        narrowed(IN, Class::Risky, Narrowing::OptionalFolder).ready(),
        narrowed(OUT, Class::Critical, Narrowing::OptionalFolder).ready(),
        delicate(OBEYED, Class::Critical).ready(),
        delicate(RUNNABLE, Class::Critical).ready(),
    ],
    doors: &[
        asks("mirror.set", ANY)
            .may(&[DOCS, FILES])
            .leaves(Exit::Beyond)
            .ready(),
        reads("mirror.list", ANY).may(&[DOCS, FILES]).ready(),
        writes("mirror.run", ANY)
            .may(&[DOCS])
            .leaves(Exit::Unseen)
            .ready(),
        writes("mirror.pause", ANY).leaves(Exit::Unseen).ready(),
        asks("mirror.drop", ANY).leaves(Exit::Beyond).ready(),
        hears("mirror.shape", ANY).ready(),
        asks("files.setAside", BY_PIECES)
            .leaves(Exit::Beyond)
            .ready(),
        asks("files.putBack", BY_PIECES)
            .leaves(Exit::Beyond)
            .ready(),
        asks("files.forgetAside", BY_PIECES).ready(),
        reads("files.listAside", BY_PIECES)
            .may(&["files.read"])
            .ready(),
    ],
};

/// Which way a mirror goes.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum MirrorWay {
    /// What is in Tisty goes to the files. It needs mirror.out.
    Out,
    /// What is in the files comes to Tisty: nothing before the person says yes to the mirror, and with asks.in nothing without their yes each time. It needs mirror.in.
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
        /// Documents and own data, together if need be; or one folder of Tisty, by itself; or places given as folders, with files and folders in them, to bring what is there. Own data only goes out: words as they are, anything else as JSON. Any other thing is refused, and so is a version or an entry of one.
        things: Few<Thing, MOST_THINGS>,
    },
    /// Whatever meets a filter.
    Every {
        /// The filter. One that looks at types, at tags or at what a header says needs docs.read.
        every: Box<Filter>,
    },
}

/// Which piece of a file. One of another format, as TOML or YAML, answers unfit to any of them, and can only be kept whole.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum PartKind {
    /// What a key holds, in a JSON file.
    Key,
    /// One line, in a Markdown or a plain text file.
    Line,
    /// What goes under a heading, in a Markdown file.
    Section,
    /// One item of a list, in a JSON file. Tisty knows its own, and never touches those of the person.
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

/// How a program of Windows is given a line to run.
#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum LineFor {
    /// For cmd.
    Cmd,
    /// For PowerShell.
    Powershell,
    /// For a shell as those of Linux, as bash.
    #[default]
    Sh,
}

/// One half of the line that calls a script, for a program that is started with no shell.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum LineHalf {
    /// The program to start, as a text.
    Program,
    /// What to start it with, as a list of texts.
    Args,
}

/// A script the person approved, named in a piece.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MirrorCall {
    /// A text the plugin picks. Wherever the piece has a value that is this text, the file gets the line that calls the script on that computer.
    pub instead: Text<LONGEST_CALLED>,
    /// The script, as processes.keep named it. Only one of the plugin's own.
    pub script: FileName,
    /// Which of its lines. Left out, the only one of a script with no names for them.
    #[serde(default)]
    pub line: Maybe<Text<LONGEST_CALLED>>,
    /// For what the line is written in a folder of Windows. Left out, sh. In any other folder it is always sh.
    #[serde(default)]
    pub windows: Maybe<LineFor>,
    /// Which half of the line goes there, for a file that keeps the program and its arguments apart. It goes with neither windows nor within. Left out, the whole line as one text.
    #[serde(default)]
    pub gives: Maybe<LineHalf>,
    /// Whether the text may have more around it in its value, as in {line} || true. With words around it, a PowerShell line does not end the shell, which by itself gives 1 for any code but 0: to give the script's own, end the value with ; exit $LASTEXITCODE. Left out, the value is that text and nothing else.
    #[serde(default)]
    pub within: Maybe<bool>,
}

/// What of a document goes to its file.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum MirrorTakes {
    /// All of it, its header too.
    Whole,
    /// All but its header.
    Body,
    /// What its only block of code holds.
    Code,
    /// The body for a file of Markdown, and the code for any other.
    ByExtension,
}

/// Where a mirror keeps the files.
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MirrorTo {
    /// The place, as places.list names it.
    pub place: Text<LONGEST_PLACE>,
    /// The file in it. It may name {title}, {id}, the parts the filter took and any field, as {status}/{title}.md. A part takes no /, unless it is asked for as {name...}. A thing that does not say that field, or says several things in it, waits. One that connects a program to an agent over MCP, by its name or by what it says, is never kept, whatever the permission. Left out, each keeps its name.
    #[serde(default)]
    pub path: Maybe<Inside>,
    /// The piece of that file, when it is not all of it. Only outwards, and with no head. Each document has an item of its own in a list, and any other piece is of one alone.
    #[serde(default)]
    pub part: Maybe<FilePart>,
    /// The approved scripts that the piece names, for a key or an item. Each computer writes its own line and only the names go to the others. Where the person has not approved one, or it is no longer as they did, the piece waits as unapproved and is not written; what was there stays. One the person paused or stopped is still approved: its line stays, and calling it runs nothing. It needs mirror.runnable and a place given for that, whatever the file is, and each change waits for the person. Left out, it names none.
    #[serde(default)]
    pub calls: Maybe<Few<MirrorCall, MOST_CALLS>>,
    /// What the fields of a thing say for it to go here. Several values are any of them. Left out, all go. It needs docs.read.
    #[serde(default)]
    pub when: Maybe<Fields>,
    /// What of each document goes to the file. Left out, all of it.
    #[serde(default)]
    pub takes: Maybe<MirrorTakes>,
    /// Words that open every file, above those of the document, just as they are sent: the last line needs its \n. They are taken off on the way back. They may not connect a program over MCP nor have one run something: nothing in a header that runs one, and no !`command`.
    #[serde(default)]
    pub head: Maybe<Sought<LONGEST_HEAD>>,
}

/// Each way on its own.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MirrorAsks {
    /// Before anything goes to the files.
    pub out: bool,
    /// Before anything in the files comes to Tisty.
    pub r#in: bool,
}

/// How a document says what its file is like, when there is none yet: words the plugin picks, among the values of one of its fields. Left out, and in what it does not say, a file ends its lines with \n and has no byte order mark.
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MirrorBorn {
    /// The field.
    pub field: Text<LONGEST_FIELD>,
    /// The word for lines that end with \r\n.
    #[serde(default)]
    pub crlf: Maybe<Text<LONGEST_MARK>>,
    /// The word for lines that end one by one as those of the document do.
    #[serde(default)]
    pub as_is: Maybe<Text<LONGEST_MARK>>,
    /// The word for a file with a byte order mark.
    #[serde(default)]
    pub bom: Maybe<Text<LONGEST_MARK>>,
    /// The word for a file whose last line ends with nothing.
    #[serde(default)]
    pub open_end: Maybe<Text<LONGEST_MARK>>,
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
    /// The name the plugin gives it, with letters, digits, dots, dashes or underscores. The one it already keeps by that name is changed. Left out, it is a new one and Tisty names it.
    #[serde(default)]
    pub mirror: Maybe<Text<LONGEST_MIRROR>>,
    /// What it keeps in step.
    pub from: MirrorFrom,
    /// Where, one or several. Left out, what is not a document yet comes to Tisty as one, in the folder the person chooses in the same question. That takes mirror.in alone, and the plugin is not told the folder. Of the rest only asks.in counts then, with shaped and cut.
    #[serde(default)]
    pub to: Maybe<Few<MirrorTo, MOST_TO>>,
    /// Which way it goes.
    pub way: MirrorWay,
    /// Whether a new file of that place becomes a document of the folder of Tisty it is kept with, which goes both ways from then on. Left out, it does not. Only with way both, one folder of Tisty in from, alone or with fields, and one place in to. A file whose document would not go back to that same file waits, and one whose document the person took away is not brought again.
    #[serde(default)]
    pub new: Maybe<bool>,
    /// In which way to ask the person every time. Left out, in none, but for what always waits, as each change of a file that another program runs.
    #[serde(default)]
    pub asks: Maybe<MirrorAsks>,
    /// Whether what the person approved on another computer waits for their yes before it first goes out on this one. After that it goes on by itself, but for what says it is for one computer, which waits each time.
    #[serde(default)]
    pub elsewhere: Maybe<bool>,
    /// Whether each thing waits for the person's yes before it first goes out, on each computer. That yes is for all the places of the mirror, and after it the thing goes on by itself.
    #[serde(default)]
    pub first: Maybe<bool>,
    /// How a new file is.
    #[serde(default)]
    pub born: Maybe<MirrorBorn>,
    /// Whether the plugin turns the files into Markdown and back, with mirror.shape. Left out, Tisty does. One that is shaped asks in no way each time, keeps no own data, and says no born, no part, no head and no takes but whole.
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
    /// The file. Without docs.read only its place, as the name may say what is in the document.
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
    /// What changed, or what would. Without docs.read each is told once in each place, as wait, whatever comes of it. With try, a file no mirror keeps yet is told only to who has files.read, and more says that there are others.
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
    /// The person or the plugin paused it, or the person put it away or said that it does not go on this computer.
    Paused,
    /// Tisty has yet to bring it up to date.
    ToWrite,
    /// The plugin may not know how it stands: it lacks docs.read, or both mirror.in and files.read for that file. It is told this whatever is there, also when Tisty waits for the person.
    Unknown,
    /// It waits for the person's yes.
    Waiting,
    /// It names a script the person has not approved on this computer, or that is no longer as they did. It takes processes.keep.
    Unapproved,
    /// The file changed.
    ChangedOutside,
    /// Both sides changed.
    ChangedBoth,
    /// The file is not there, or its folder lost all it had.
    Missing,
    /// One side was left with no words, and Tisty does not empty the other.
    Blank,
    /// Another document goes to the same file, so neither is written.
    Shared,
    /// Its document goes to another file now, or left the mirror, and this one stayed.
    Behind,
    /// Its place is not here now, as a disk that is away.
    NoPlace,
    /// The person has yet to say where its place is on this computer, or to choose it again.
    Unplaced,
    /// It cannot be done.
    Cannot,
}

/// Why something stands as it does in a mirror. A later Tisty may tell others: one a plugin does not know goes by its state.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum MirrorWhy {
    /// Both sides say the same.
    InStep,
    /// Tisty has yet to bring it up to date.
    ToWrite,
    /// Its document is on another computer of the person and has yet to arrive.
    Arriving,
    /// The person paused it on this computer.
    Paused,
    /// The plugin paused it on this computer.
    PausedByIt,
    /// Its document is archived.
    Archived,
    /// The person said that it does not go on this computer.
    NotHere,
    /// The plugin lacks docs.read.
    NoDocs,
    /// The plugin lacks both mirror.in and files.read for that file.
    NoFiles,
    /// The plugin is off on this computer.
    Off,
    /// Some of its words are not the person's own.
    Others,
    /// It was changed on another computer of the person.
    Elsewhere,
    /// It has not gone out yet.
    First,
    /// The person is asked each time.
    Asks,
    /// The file has the name of an earlier document, and would be a new one.
    Alike,
    /// Another program would run part of it as it reads it.
    Runs,
    /// It holds a password or a key.
    Keys,
    /// The file already has covered keys.
    Marked,
    /// The file holds a key that cannot be covered whole.
    Showing,
    /// The mirror lacks the person's yes on this computer.
    Unagreed,
    /// It names a script that is not approved on this computer.
    Unapproved,
    /// It changed in Tisty, and the mirror only brings what is in the file.
    OnlyBack,
    /// It changed in Tisty, and the plugin may not write in that place.
    NotOut,
    /// The file changed, and the plugin may not bring it.
    NotBack,
    /// The file changed, and the mirror only writes it.
    Outside,
    /// The file went back to something it said before.
    Older,
    /// The file was already there with other words.
    Stranger,
    /// That piece of the file was already there with other words.
    StrangerPiece,
    /// Both sides changed.
    Both,
    /// The file is not there any more.
    Gone,
    /// Its folder is there and lost all it had.
    Emptied,
    /// One side was left with no words.
    Blank,
    /// Another document goes to the same file.
    Two,
    /// Its document does not go to this file any more.
    Behind,
    /// Its folder is not here now.
    NoPlace,
    /// The file is in the cloud and is not downloaded here.
    Away,
    /// The person has yet to choose its folder on this computer.
    Unplaced,
    /// Its folder leads somewhere else now, and the person has to choose it again.
    Moved,
    /// The system does not let Tisty into its folder.
    Shut,
    /// It holds a password or a key, and stays as it is.
    Secret,
    /// Its document has a covered key, whose mark would replace the real one.
    Covered,
    /// Its title or its fields make no name for a file.
    Astray,
    /// The same thing is in the file more than once.
    Repeated,
    /// It connects another program to a service.
    Connects,
    /// Tisty does not let it be kept in that file.
    Barred,
    /// It cannot be kept in that file for another reason.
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
    /// Ask for the yes it lacks here, with mirror.set and the same it was set with.
    Set,
    /// Undo it, with mirror.drop.
    Drop,
}

/// One of the files a thing is kept in.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct MirrorEnd {
    /// The file. Without docs.read only its place, as the name may say what is in the document.
    pub to: Thing,
    /// The piece of it, or null when it is all of it.
    pub part: Option<FilePart>,
    /// How it stands.
    pub state: MirrorState,
    /// Why it stands so.
    pub why: MirrorWhy,
    /// What waits for the person in this file, for reviews.open, or null. One about a password or a key has none, as it is answered in Tisty alone.
    pub review: Option<String>,
    /// The way it goes with the person's yes, or null when it lacks anything else, when they have to choose a side, and when the plugin may not know.
    pub asks: Option<MirrorWay>,
    /// The way that is stopped while the other goes on, as the person took back what it needs: a permission, or what the plugin may do in that place. Null when none is.
    pub stopped: Option<MirrorWay>,
    /// What else holds that piece, or null.
    pub against: Option<PartAgainst>,
    /// The other documents that go to the same file. Empty when it goes alone, and without docs.read.
    pub rivals: Vec<Thing>,
    /// When the file last changed, in UTC. Null when there is none, or when the plugin may not know.
    pub changed_at: Option<String>,
    /// How it stands and why, in the person's language.
    pub said: String,
}

/// Who said that something stands still.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum PausedBy {
    /// The person, and only they let it go on.
    Person,
    /// The plugin.
    Plugin,
}

/// One pause, as mirror.pause takes it to let it go on.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct MirrorPaused {
    /// The thing alone that stands still, or null when it is all the mirror keeps.
    pub of: Option<Thing>,
    /// The place alone where it does, or null when it is in all of them.
    pub place: Option<String>,
    /// Who said it.
    pub by: PausedBy,
}

/// One thing a mirror keeps in step, or the mirror itself while it has none.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct MirrorCard {
    /// The name of the mirror.
    pub mirror: String,
    /// What it keeps. Null when it is only outside, when the mirror has nothing to keep yet, and when it chooses by what they say and the plugin has no docs.read. Those two have no ends either, but for the places that wait for the person.
    pub of: Option<Thing>,
    /// Which way it goes.
    pub way: MirrorWay,
    /// The worst of how its files stand.
    pub state: MirrorState,
    /// How it stands and why, in the person's language.
    pub said: String,
    /// What can be done.
    pub may: Vec<MirrorMay>,
    /// Each pause that holds it, or a part of it. Empty when none does.
    pub paused: Vec<MirrorPaused>,
    /// What reviews.open takes to show it, or null when nothing waits.
    pub review: Option<String>,
    /// Each file it is kept in. Without docs.read, each place once.
    pub ends: Vec<MirrorEnd>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MirrorList {
    /// One mirror, by its name. Left out, all the plugin keeps.
    #[serde(default)]
    pub mirror: Maybe<Text<LONGEST_MIRROR>>,
    /// One document, one key of its own data, or a folder of Tisty for all in it. Left out, all.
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
    /// One document or one key of its own data alone. Left out, all.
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
    /// One document or one key of its own data alone. Left out, all.
    #[serde(default)]
    pub of: Maybe<Thing>,
    /// One of its places alone. Left out, all.
    #[serde(default)]
    pub place: Maybe<Text<LONGEST_PLACE>>,
    /// True to pause, false to go on. On this computer alone.
    pub paused: bool,
}

/// What a mirror lets go of: one thing, or several at once.
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema), schemars(inline))]
#[serde(untagged)]
pub enum MirrorDropOf {
    One(Thing),
    Several(#[cfg_attr(feature = "contract", schemars(length(min = 1)))] Few<Thing, MOST_AT_ONCE>),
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
    /// One document alone, or several, fifty at most. The mirror stays. With remove, the files they left behind go, all of them or none, and each document is paused on this computer in every place it still goes to. Without it, each leaves the mirror on all the person's computers, with its file and its document as they are, until the person lets it back in.
    #[serde(default)]
    pub of: Maybe<MirrorDropOf>,
    /// One of its places alone. The mirror stays, and is paused there. Only with remove, or with of.
    #[serde(default)]
    pub place: Maybe<Text<LONGEST_PLACE>>,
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

#[derive(Debug, Deserialize, Serialize)]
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
    /// Each one, in order. Those with the same key are put together. Into a file, one alone, with no key and no fields.
    /// Empty when the piece has nothing to bring. A file with none in any piece waits.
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

#[cfg(test)]
#[path = "mirror_test.rs"]
mod tests;
