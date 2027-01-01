use serde::{Deserialize, Serialize};

use super::things::{FileName, LONGEST_PLACE, Named, Outcome, Settled, Thing};
use super::{Call, Count, Few, Listed, Maybe, Sought, Text};
use crate::family::{Exit, Family, asks, permission, reads, writes};
use crate::permission::Class;

pub const MOST_SCRIPTS: usize = 20;
/// Approved at once for one plugin.
pub const MOST_KEPT: usize = 200;
/// All the scripts of one question together, so a whole message still holds them.
pub const SCRIPTS_AT_MOST: usize = 900_000;
pub const MOST_SECONDS: usize = 600;
pub const SECONDS: usize = 60;
pub const MOST_KEPT_VARS: usize = 16;
pub const MOST_LINES: usize = 32;
pub const MOST_VARS: usize = 16;
pub const MOST_ANSWERS: usize = 8;
pub const MOST_CONDITIONS: usize = 8;
pub const MOST_ROWS: usize = 16;
pub const LONGEST_NAMED: usize = 64;
pub const LONGEST_SAID: usize = 4_000;
pub const LONGEST_USED: usize = 200;

const KEEP: &str = "processes.keep";

pub const FAMILY: Family = Family {
    permissions: &[permission(KEEP, Class::Critical).ready()],
    doors: &[
        asks("processes.keep", &[KEEP])
            .may(&["platform.wsl", "files.pick", "files.read"])
            .leaves(Exit::Beyond)
            .ready(),
        reads("processes.list", &[KEEP]).ready(),
        writes("processes.drop", &[KEEP]).ready(),
    ],
};

/// Where a script works.
#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ScriptWhere {
    /// In its place, or in an empty folder of Tisty's when it has none.
    #[default]
    Place,
    /// In the folder of whoever calls it, whichever that is.
    Caller,
}

/// Something of the caller's that is there, or is not.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(untagged, deny_unknown_fields)]
pub enum ScriptWhen {
    /// A field at the top of the JSON it sends in. One that is null is not there.
    Field {
        /// Its name.
        field: Text<LONGEST_NAMED>,
        /// Whether it has to be there, or to be missing.
        there: bool,
    },
    /// A variable of its environment.
    Var {
        /// Its name.
        var: Text<LONGEST_NAMED>,
        /// Whether it has to be there, or to be missing.
        there: bool,
    },
}

/// A way for a script to end that is no code of its own.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ScriptEnd {
    /// It gave a code no other row names, or none at all.
    AnyOther,
    /// It ran out of time, and was stopped with all it started.
    Late,
    /// It could not run.
    NotRun,
}

/// How a script ended: the code it gave, or one of these words.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema), schemars(inline))]
#[serde(untagged)]
pub enum ScriptOn {
    Code(i32),
    End(ScriptEnd),
}

/// Words a line writes in place of the script's own.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ScriptSays {
    /// The words. Where they say {{errors}} go the script's own errors, and {{errors:json}} fits them inside a JSON string: their first 2000 characters. Empty, nothing is written.
    pub text: Sought<LONGEST_SAID>,
    /// What goes in that spot when the script wrote no errors. Left out, nothing.
    #[serde(default)]
    pub silent: Maybe<Sought<LONGEST_SAID>>,
    /// Whether those errors go without the spaces and line ends around them. Left out, they go as they are.
    #[serde(default)]
    pub trim: bool,
}

/// How often one answer may come.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ScriptTimes {
    /// Once in a round. When none of those fields comes, every time.
    Once,
    /// Never twice in a row. When none of those fields comes, never.
    NotTwice,
}

/// Keeps an answer from coming again and again, as when a mail program calls for each message and is to answer once in each conversation. It remembers what it said for a week. Kept back, the caller is told nothing and all is well.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ScriptRepeat {
    /// How often it may come.
    pub times: ScriptTimes,
    /// The fields of what the caller sends in that tell one of its rounds from another.
    pub by: Few<Text<LONGEST_NAMED>, MOST_CONDITIONS>,
    /// The field where the caller itself says whether it had this answer just before, as one that tries again may.
    #[serde(default)]
    pub told: Maybe<Text<LONGEST_NAMED>>,
}

/// What a line answers when its script ends one way.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ScriptRow {
    /// How it ended. No two rows of an answer say the same.
    pub on: ScriptOn,
    /// What goes to the output. Left out, what the script wrote there.
    #[serde(default)]
    pub output: Maybe<ScriptSays>,
    /// What goes to the errors. Left out, what the script wrote there.
    #[serde(default)]
    pub errors: Maybe<ScriptSays>,
    /// The code. Left out, the script's own. When it gave none: 1 if something else ended it, and 0 if it ran out of time or could not run.
    #[serde(default)]
    pub code: Maybe<u8>,
    /// How often this may be answered. Left out, every time.
    #[serde(default)]
    pub repeat: Maybe<ScriptRepeat>,
    /// Whether this answer stops what the caller was about to do. The person reads it as yours, and it is kept with the run. Left out, it does not.
    #[serde(default)]
    pub stops: bool,
}

/// What a line answers while some conditions hold.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ScriptAnswer {
    /// What has to hold, all of it. Left out, it always does.
    #[serde(default)]
    pub when: Maybe<Few<ScriptWhen, MOST_CONDITIONS>>,
    /// What it answers, by how the script ended. An end with no row hands on what the script wrote. Left out, the script does not run at all.
    #[serde(default)]
    pub rows: Maybe<Few<ScriptRow, MOST_ROWS>>,
}

/// One of the ways to call a script.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ScriptLine {
    /// Its name, in lowercase letters, digits and dashes.
    pub line: Text<LONGEST_NAMED>,
    /// The variables the script finds when it is called this way, named in capital letters, digits and underscores. The ones known to say where code is loaded from are refused, and so are the ones Tisty's own programs read, such as TISTY_DATA.
    #[serde(default)]
    pub vars: Maybe<Named<Sought<LONGEST_SAID>, MOST_VARS>>,
    /// What it answers its caller. The first whose conditions hold is the one that counts. Left out, all is handed on as the script writes it. When one does, nothing goes out until the script ends, and of what it wrote, up to 1 MB of output and 64 KB of errors. For the ones that look at a field, the caller has ten seconds to send in all it has, up to 16 MB, as JSON. When it is something else or does not come whole, the script does not run and the caller is told with code 1.
    #[serde(default)]
    pub answers: Maybe<Few<ScriptAnswer, MOST_ANSWERS>>,
    /// The field of what the caller sends in that says what the call is for, such as the name of a tool. Of its value, the plain letters, the digits and _ - . : @ are kept with the run, up to 64, for the person to know it by, and nothing else of what came. To look at it, the caller has the same time and the same limits as for the conditions. Left out, nothing is kept.
    #[serde(default)]
    pub about: Maybe<Text<LONGEST_NAMED>>,
}

/// A script to approve, with all that says how it runs.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ScriptAsked {
    /// Its name, in lowercase letters, digits, dots, dashes and underscores, up to 64. It ends in .ps1, .sh, .py or .js, and that says what runs it. One of Python names utf-8 as its encoding, or none.
    pub name: FileName,
    /// The script, whole. The person reads all of it before they say yes. Left out, it is the one from says.
    #[serde(default)]
    pub script: Maybe<String>,
    /// A file of a place the plugin may read, that holds the script: it needs what files.read needs for it. Tisty reads it when it asks, the person is shown the file too, and the plugin is not told what it holds. If the file changes later the approved one goes on running as it was, and asking again brings in the change. One of the two is said, this or script.
    #[serde(default)]
    pub from: Maybe<Thing>,
    /// In which programs it will be used and when, in a few words. The person reads them as yours, since Tisty cannot check them. No part of what they approve: a change in these words alone asks nothing. Left out, none are shown.
    #[serde(default)]
    pub used: Maybe<Text<LONGEST_USED>>,
    /// What it hangs from: a document, one of its entries, a task or a folder the plugin may read. An entry counts as its document. While that is in the trash the script does not run. Once it is deleted for good, here or on another computer, the approval goes with it, as with processes.drop. Tisty sees to it while it is open. Left out, it hangs from nothing.
    #[serde(default)]
    pub of: Maybe<Thing>,
    /// A folder the person gave for good, as places.list names it. Whatever it was given for, the script may write there. One inside a Linux distribution of WSL has the script run in that distribution, and needs platform.wsl. Once the person takes that folder back or gives another under that name, the script stops, and runs again only with a new yes. With where as caller only the distribution counts, so one that is in none is refused, nothing of this folder is used and taking it back stops nothing.
    #[serde(default)]
    pub place: Maybe<Text<LONGEST_PLACE>>,
    /// Where it works. Left out, in its place.
    #[serde(default, rename = "where")]
    pub works: Maybe<ScriptWhere>,
    /// How long it may take, in seconds. Left out, a minute.
    #[serde(default)]
    pub seconds: Maybe<Count<MOST_SECONDS>>,
    /// The variables that load code and that it still takes from its caller, as NODE_PATH or PYTHONPATH. The person is told. Left out, none.
    #[serde(default)]
    pub keeps: Maybe<Few<Text<LONGEST_NAMED>, MOST_KEPT_VARS>>,
    /// The ways to call it. Left out, there is one, with no name, that hands on all as the script writes it.
    #[serde(default)]
    pub lines: Maybe<Few<ScriptLine, MOST_LINES>>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ProcessesKeep {
    /// The scripts, in one question for all of them. All are approved, or none.
    pub scripts: Few<ScriptAsked, MOST_SCRIPTS>,
}

/// The same call as one text, for a program that keeps the line of a shell. Each gives the script's own code.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ScriptWritten {
    /// For cmd, or null when Tisty is in a folder that no line of cmd can name.
    pub cmd: Option<String>,
    /// For PowerShell.
    pub powershell: String,
    /// For sh and those that read as it does.
    pub sh: String,
}

/// A line another program calls a script with. It stays the same for as long as the script is approved.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ScriptCall {
    /// Its name, or null when the script has a single line with none.
    pub line: Option<String>,
    /// The program to start, which is Tisty's own on this computer.
    pub program: String,
    /// What to start it with, each as it goes.
    pub args: Vec<String>,
    /// All of that written as one text, with its quotes.
    pub written: ScriptWritten,
}

/// A script and the lines it is called with.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ScriptCalls {
    /// Its name.
    pub script: String,
    /// Its lines, in the order they were sent.
    pub lines: Vec<ScriptCall>,
}

/// What the person approved.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ScriptsKept {
    /// How it ended.
    pub answer: Outcome,
    /// Each script with its lines. Empty when they said no.
    pub items: Vec<ScriptCalls>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ProcessesList {
    /// One script, by its name. Left out, all the plugin has approved.
    #[serde(default)]
    pub script: Maybe<FileName>,
}

/// Whether a call to a script would run it now.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ScriptState {
    /// It would.
    Ready,
    /// The person paused it.
    Paused,
    /// What it hangs from is in the trash. It runs again once that is back.
    Away,
    /// Its place is not there, leads somewhere else or was taken back.
    PlaceMissing,
    /// Its Linux distribution is no longer on this computer.
    DistroMissing,
    /// What Tisty keeps of it is not what the person approved. It takes a new yes.
    Changed,
    /// The program that ran it when the person approved it is not there now. It takes a new yes.
    NoProgram,
    /// This version of Tisty cannot read what was approved. It can still be dropped.
    Unreadable,
}

/// A script the person approved.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ScriptCard {
    /// Its name.
    pub script: String,
    /// The lines it is called with.
    pub lines: Vec<ScriptCall>,
    /// What it hangs from, or null when it hangs from nothing or from something the plugin may not read now.
    pub of: Option<Thing>,
    /// Its place, as places.list names it, or null when it has none.
    pub place: Option<String>,
    /// Where it works, or null when that cannot be read.
    #[serde(rename = "where")]
    pub works: Option<ScriptWhere>,
    /// How long it may take, in seconds, or null when that cannot be read.
    pub seconds: Option<u32>,
    /// When the person approved it, or null when that cannot be read.
    pub at: Option<String>,
    /// Whether a call would run it now.
    pub state: ScriptState,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ProcessesDrop {
    /// The script, by its name.
    pub script: FileName,
}

impl Call for ProcessesKeep {
    const NAME: &'static str = "processes.keep";
    type Value = ScriptsKept;
}

impl Call for ProcessesList {
    const NAME: &'static str = "processes.list";
    type Value = Listed<ScriptCard>;
}

impl Call for ProcessesDrop {
    const NAME: &'static str = "processes.drop";
    type Value = Settled;
}

#[cfg(feature = "contract")]
pub(super) mod told;
