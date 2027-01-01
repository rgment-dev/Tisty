use serde::{Deserialize, Serialize};

#[cfg(tisty_flag = "plugin_api_next")]
use super::Sought;
use super::docs::Body;
#[cfg(tisty_flag = "plugin_api_next")]
use super::things::{LONGEST_PLACE, Named};
use super::{Answer, Call, Maybe, Text};

pub const LONGEST_NOTICE: usize = 120;
pub const LONGEST_OPENED: usize = 200;
pub const SCRIPT_AT_MOST: usize = 64 * 1024;
pub const SHORTEST_RUN_MS: u64 = 1_000;
pub const LONGEST_RUN_MS: u64 = 600_000;
pub const RUN_MS: u64 = 60_000;
/// What a script is sent, and as much again of what it writes.
pub const RUN_CARRIES: usize = 1024 * 1024;
#[cfg(tisty_flag = "plugin_api_next")]
pub const MOST_RUN_VARS: usize = 10;
#[cfg(tisty_flag = "plugin_api_next")]
pub const LONGEST_RUN_VAR: usize = 500;
#[cfg(tisty_flag = "plugin_api_next")]
pub type RunVars = Named<Sought<LONGEST_RUN_VAR>, MOST_RUN_VARS>;

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "What a notice opens when it is pressed.")
)]
#[serde(rename_all = "kebab-case")]
pub enum NoticeKind {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "A task. It needs ui.open.")
    )]
    Task,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "A document. It needs ui.open.")
    )]
    Doc,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "One of the plugin's own views. It needs ui.views.")
    )]
    View,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "Where a notice takes the person.")
)]
#[serde(deny_unknown_fields)]
pub struct NoticeOpens {
    #[cfg_attr(feature = "contract", schemars(description = "What it opens."))]
    pub kind: NoticeKind,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Its id, or that of the view in the manifest.")
    )]
    pub id: Text<LONGEST_OPENED>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct NoticesShow {
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What it says, up to 120 characters and shown on one line. The heading is the plugin's name, which Tisty writes.",
            length(min = 1, max = LONGEST_NOTICE)
        )
    )]
    pub text: String,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Where it takes the person when it is pressed. Left out, it brings Tisty to the front."
        )
    )]
    pub open: Maybe<NoticeOpens>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "Whether a notice went out.")
)]
pub struct Shown {
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "False when the person is in focus mode: say it in the plugin's own page."
        )
    )]
    pub shown: bool,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProcessesRun {
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The name of the script. It ends in .ps1, .sh, .py or .js, and that says what runs it. One of Python names utf-8 as its encoding, or none."
        )
    )]
    pub name: String,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The script, whole, up to 64 KB of UTF-8. The person reads all of it before they say yes."
        )
    )]
    pub script: String,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "How long it may run, from 1,000 to 600,000 milliseconds. Left out, it is 60,000.",
            range(min = SHORTEST_RUN_MS, max = LONGEST_RUN_MS)
        )
    )]
    pub timeout_ms: Maybe<u64>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What the script reads from its standard input, up to 1 MB of UTF-8, as long as the whole call fits in one message. The person may look at it before they say yes. Left out, it reads nothing.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub input: Maybe<String>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Whether what it writes to its standard output comes back. The person is told that the plugin will read it. Left out, it is not kept.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub output: Maybe<bool>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "A folder the person gave for good, as places.list names it, for the script to work in. Whatever it was given for, the script may write there. One inside a Linux distribution of WSL has the script run in that distribution, and needs platform.wsl. Left out, it works in an empty folder of its own.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub place: Maybe<Text<LONGEST_PLACE>>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The variables the script finds in its environment, up to 10, each a name and its text. A name is TISTY_ and then capital letters, digits and underscores, 64 characters at most, and never one that Tisty's own programs read, such as TISTY_DATA. A text is one line of 1 to 500 characters, with no control character and no space at either end. The person reads each name and text before they say yes. Left out, it gets none.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub vars: Maybe<RunVars>,
}

/// What a script wrote to its standard output, read as UTF-8.
#[cfg(tisty_flag = "plugin_api_next")]
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ProcessOutput {
    /// The words, up to 1 MB, as they were written, but for the lines that come covered. Empty when a password or a key Tisty knows could not be covered line by line.
    pub text: String,
    /// Whether there was more than fits. Then it ends at a space or at the end of a line, never in the middle of a word.
    pub cut: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "How a script ended.")
)]
#[serde(rename_all = "camelCase")]
pub struct ProcessEnded {
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Done when they said yes and it ran, however it ended; declined when they said no, which is no error."
        )
    )]
    pub answer: Answer,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The code it ended with, or null when it was cut, by its time or by the person, or did not run."
        )
    )]
    pub code: Option<i32>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What it wrote to its error output, up to 64 KB, or null when it did not run. Its standard output is not kept."
        )
    )]
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    pub error: Option<Body>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What it wrote to its error output, up to 64 KB, or null when it did not run."
        )
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub error: Option<Body>,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Whether it was cut for running too long.")
    )]
    pub timed_out: bool,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "How long it ran, in milliseconds, or null when it did not.")
    )]
    pub took_ms: Option<u64>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What it wrote to its standard output, when output asked for it, or null.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub output: Option<ProcessOutput>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "How many lines of what it wrote, to either, hold a password or a key Tisty knows. They come covered. When that is not enough, all it wrote there comes empty and counts as one at least. Tisty does not tell which.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub veiled: u32,
}

impl Call for NoticesShow {
    const NAME: &'static str = "notices.show";
    type Value = Shown;
}

impl Call for ProcessesRun {
    const NAME: &'static str = "processes.run";
    type Value = ProcessEnded;
}

#[cfg(feature = "contract")]
mod told;
