use serde::de::{Deserializer, Error};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::things::{FileName, LONGEST_PATH, Outcome, Thing};
use super::{Call, Few, Line, Listed, Maybe, Text};
use crate::family::{Family, asks, permission, reads, writes};
use crate::manifest::hidden_or_reordering;
use crate::permission::Class;

pub const MOST_USES: usize = 5;
pub const MOST_SUGGESTED: usize = 32;
pub const LONGEST_SUGGESTED: usize = 300;
pub const LONGEST_PLACE_NAME: usize = 32;
pub const LONGEST_PLACE_TITLE: usize = 40;
pub const MOST_ENDINGS: usize = 20;
pub const LONGEST_ENDING: usize = 20;
pub const LONGEST_PLACE: usize = 64;
pub const LONGEST_AFTER: usize = 200;
/// In base64, so a whole message still holds it.
pub const LONGEST_BYTES: usize = 900_000;
pub const LARGEST_ADDED: u64 = 25 * 1024 * 1024;
pub const MOST_ADDED_A_DAY: usize = 2_000;
pub const BYTES_ADDED_A_DAY: u64 = 1024 * 1024 * 1024;

const PICK: &str = "files.pick";
const READ: &str = "files.read";
const ATTACHED: &str = "files.attached";
const ATTACHED_CONTENT: &str = "files.attached-content";
const ADD: &str = "files.add";

pub const FAMILY: Family = Family {
    permissions: &[
        permission(PICK, Class::Medium).ready(),
        permission(READ, Class::Risky).ready(),
        permission(ATTACHED, Class::Medium).ready(),
        permission(ATTACHED_CONTENT, Class::Risky).ready(),
        permission(ADD, Class::Medium).ready(),
    ],
    doors: &[
        asks(
            "places.ask",
            &[
                PICK,
                READ,
                "mirror.in",
                "mirror.out",
                "mirror.obeyed",
                "mirror.runnable",
            ],
        )
        .may(&["platform.wsl"])
        .ready(),
        reads("places.list", &[]).ready(),
        reads("files.list", &[PICK, ATTACHED, READ])
            .outside()
            .ready(),
        asks("files.read", &[PICK, ATTACHED, READ, ATTACHED_CONTENT])
            .may(&["secrets.pass"])
            .gives()
            .ready(),
        writes("files.add", &[ADD]).may(&[PICK, READ]).ready(),
    ],
};

/// Whether the person picks files or a folder.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum PlaceKind {
    /// Files, each by itself.
    Files,
    /// A folder, with all that is in it, what comes later too.
    Folder,
}

/// What a plugin does in a place.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum PlaceUse {
    /// Reads what is there. It needs files.read, or files.pick when it is for once.
    Read,
    /// Brings what is there into Tisty. It needs mirror.in.
    In,
    /// Writes there. It needs mirror.out.
    Out,
    /// Writes there texts that another program reads and obeys. It needs mirror.obeyed.
    Obeyed,
    /// Writes there what another program runs, and its settings. It needs mirror.runnable.
    Runnable,
}

/// How a place stands on this computer.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum PlaceState {
    /// It is there.
    Ready,
    /// It was chosen, and it is not there now.
    Missing,
    /// Where it goes on this computer is not known, as when its Linux distribution is gone.
    Unset,
    /// The person said it does not go on this computer.
    NotHere,
    /// The system does not let Tisty in.
    Barred,
    /// What it was suggested by leads somewhere else now. It is read as before, and nothing is written there until the person chooses again.
    Moved,
    /// It is in a Linux distribution that is not running. Tisty does not start it.
    Stopped,
}

/// The name a plugin gives a place it suggests: lowercase letters, digits and hyphens, with a letter first.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(inline, transparent)
)]
pub struct PlaceName(Text<LONGEST_PLACE_NAME>);

impl PlaceName {
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl<'de> Deserialize<'de> for PlaceName {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let said = Text::deserialize(from)?;
        match crate::placed::names(said.as_str()) {
            true => Ok(Self(said)),
            false => Err(D::Error::custom("name")),
        }
    }
}

/// What the person reads a place is called: one line that cannot pass for a path, nor cover the one under it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(inline, transparent)
)]
pub struct PlaceTitle(Line<LONGEST_PLACE_TITLE>);

impl PlaceTitle {
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl<'de> Deserialize<'de> for PlaceTitle {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let said = Line::deserialize(from)?;
        match names_alone(said.as_str()) {
            true => Ok(Self(said)),
            false => Err(D::Error::custom("title")),
        }
    }
}

// What separates the names of a path, and what looks like it.
const SLASHES: &str =
    "/\\\u{2044}\u{2215}\u{2216}\u{2571}\u{2572}\u{29f5}\u{29f8}\u{29f9}\u{fe68}\u{ff0f}\u{ff3c}";
// As many marks on one letter as writing needs.
const MOST_MARKS: usize = 2;

fn names_alone(said: &str) -> bool {
    let marks = |c: char| matches!(c, '\u{300}'..='\u{36f}' | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}' | '\u{20d0}'..='\u{20ff}' | '\u{fe20}'..='\u{fe2f}');
    let stacked = said
        .split(|c| !marks(c))
        .any(|run| run.chars().count() > MOST_MARKS);
    !stacked
        && !said
            .chars()
            .any(|c| hidden_or_reordering(c) || SLASHES.contains(c))
}

/// Where to look: {home}/notes, {env:NOTES_HOME|{home}/notes} for a folder a variable may move, or {home}/notes-* for each whose name starts so.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(inline, transparent)
)]
pub struct Whereabouts(Text<LONGEST_SUGGESTED>);

impl Whereabouts {
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl<'de> Deserialize<'de> for Whereabouts {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let said = Text::deserialize(from)?;
        match crate::placed::Suggested::read(said.as_str()) {
            Some(_) => Ok(Self(said)),
            None => Err(D::Error::custom("at")),
        }
    }
}

/// A place a plugin suggests.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Suggest {
    /// What the plugin calls it: lowercase letters, digits and hyphens. It names the place on every computer.
    pub place: PlaceName,
    /// Where it is: {home}/notes, {env:NOTES_HOME|{home}/notes} for a folder a variable may move, or {home}/notes-* for each whose name starts so.
    pub at: Whereabouts,
    /// What the person sees it called, such as Notes, always with where it is. It takes no slashes. Left out, or with a * in at, the name of its folder.
    #[serde(default)]
    pub title: Maybe<PlaceTitle>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PlacesAsk {
    /// Whether the person picks files or a folder.
    pub kind: PlaceKind,
    /// What the plugin will do there, all of it. The picker says so.
    pub uses: Few<PlaceUse, MOST_USES>,
    /// Whether it is for this time alone: it is forgotten when the page closes. Left out, it is for good.
    #[serde(default)]
    pub once: Maybe<bool>,
    /// Where the person may want to look. Tisty shows them all of it, those that are not there yet apart, and never tells the plugin which are.
    #[serde(default)]
    pub suggest: Maybe<Few<Suggest, MOST_SUGGESTED>>,
    /// Whether to look for what it suggests in each Linux distribution of this computer too. It needs platform.wsl.
    #[serde(default)]
    pub distros: Maybe<bool>,
    /// The endings of the files it takes, without the dot. Left out, any. For files, the picker shows those first. For a folder to bring from, the person is told them and no mirror brings any other from there: their last yes counts, and a folder already given for any stays so.
    #[serde(default)]
    pub endings: Maybe<Few<Text<LONGEST_ENDING>, MOST_ENDINGS>>,
    /// A place the plugin already has, to do more there or to say where it goes on this computer.
    #[serde(default)]
    pub place: Maybe<Text<LONGEST_PLACE>>,
}

/// A place outside Tisty the person chose for the plugin.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct PlaceCard {
    /// Its name for the other calls. Never where it is.
    pub place: String,
    /// What the person sees it called: of a file, its name with its ending.
    pub title: String,
    /// Whether it is files or a folder.
    pub kind: PlaceKind,
    /// What the person lets the plugin do there.
    pub uses: Vec<PlaceUse>,
    /// Whether it is for this time alone.
    pub once: bool,
    /// How it stands on this computer.
    pub state: PlaceState,
    /// The name the plugin suggested it by, or null when the person looked for it.
    pub suggested: Option<String>,
    /// The Linux distribution it is in, or null.
    pub distro: Option<String>,
}

/// What the person chose.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct PlacesChosen {
    /// How it ended.
    pub answer: Outcome,
    /// What they chose. Empty when they said no.
    pub items: Vec<PlaceCard>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PlacesList {}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FilesList {
    /// Where to look: a place or a folder in it, a document, a task, or a folder of Tisty for the files of its documents. A single file gives its own card.
    pub of: Thing,
    /// The endings to list, without the dot. Left out, any.
    #[serde(default)]
    pub endings: Maybe<Few<Text<LONGEST_ENDING>, MOST_ENDINGS>>,
    /// Whether to look in the folders below too. Left out, it does.
    #[serde(default)]
    pub deep: Maybe<bool>,
    /// What next said, for the page that follows.
    #[serde(default)]
    pub after: Maybe<Text<LONGEST_PATH>>,
}

/// One file.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct FileCard {
    /// The file, to name it in the other calls.
    pub of: Thing,
    /// What it is called, with its ending.
    pub name: String,
    /// Its type, as image/png.
    pub media: String,
    /// Its type in the person's language.
    pub media_said: String,
    /// How many bytes it holds.
    pub bytes: u64,
    /// Its size in the person's language.
    pub size_said: String,
    /// When it last changed, in UTC, or null when nothing on this computer tells.
    pub changed_at: Option<String>,
    /// When it last changed, in the person's language, or null.
    pub changed_said: Option<String>,
}

/// The form a file is given in. Tisty turns it into that form, so no plugin has to know the format.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum FileForm {
    /// Its words as they are.
    Text,
    /// Its bytes.
    Bytes,
    /// A small image of it. An SVG has none and is refused as unfit: it is read as text.
    Preview,
    /// Its words as Markdown, also from a docx and from HTML.
    Markdown,
    /// Its rows, from CSV and the like.
    Table,
    /// What a calendar holds, from an ics.
    Events,
    /// Its values, from JSON, JSONL, TOML and XML: a tag of XML comes with its attributes and what is inside.
    Data,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FilesRead {
    /// The file, as files.list names it.
    pub of: Thing,
    /// The form to give it in.
    pub form: FileForm,
    /// What next said, for the part that follows.
    #[serde(default)]
    pub after: Maybe<Text<LONGEST_AFTER>>,
}

/// One event of a calendar.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct FileEvent {
    /// What the calendar calls it, the same each time it is read.
    pub id: String,
    /// What it is.
    pub title: String,
    /// When it starts, as 2026-12-21 for a whole day or 2026-12-21T09:30 in the person's own time.
    pub starts_at: String,
    /// The last day it takes, or the hour it ends, told the same way, or null.
    pub ends_at: Option<String>,
    /// Where it is, or null.
    pub location: Option<String>,
    /// What else it says, or null.
    pub text: Option<String>,
}

/// What a file holds, in the form that was asked for.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(tag = "form", rename_all = "kebab-case")]
pub enum FileContent {
    /// Its words as they are.
    Text {
        /// The words.
        text: String,
    },
    /// Its bytes.
    Bytes {
        /// The bytes, in base64.
        bytes: String,
    },
    /// A small image of it.
    Preview {
        /// The image, in base64.
        bytes: String,
        /// Its type, as image/png.
        media: String,
        /// How wide it is, in pixels: 640 at most, as its height.
        width: u32,
        /// How tall it is, in pixels.
        height: u32,
    },
    /// Its words as Markdown.
    Markdown {
        /// The Markdown.
        text: String,
    },
    /// Its rows.
    Table {
        /// Each row, with the words of each cell. The first one names them when the file does.
        rows: Vec<Vec<String>>,
    },
    /// What a calendar holds.
    Events {
        /// Each event. One that repeats comes once for each day it falls on, from a year ago to a year from now, and one whose repeat Tisty does not follow comes on its first day alone.
        items: Vec<FileEvent>,
    },
    /// Its values.
    Data {
        /// The value, as JSON would write it.
        value: Value,
    },
}

/// A file, read.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct FileRead {
    /// The file.
    pub of: Thing,
    /// What it holds.
    pub content: FileContent,
    /// Names what it holds, whichever the form.
    pub print: String,
    /// How many passwords or keys are covered in it.
    pub veiled: u32,
    /// Whether Tisty could not look for passwords or keys in it, because it is no text.
    pub unchecked: bool,
    /// What to send back as after for the part that follows, or null when this is the last.
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FilesAdd {
    /// What it is called, with its ending, which for a file of a place is the one it has there.
    pub name: FileName,
    /// What it holds: loose words, or a file of a place the plugin may read. Left out, bytes says it.
    #[serde(default)]
    pub from: Maybe<Thing>,
    /// What it holds, in base64. Left out, from says it.
    #[serde(default)]
    pub bytes: Maybe<Text<LONGEST_BYTES>>,
}

/// What came of keeping a file inside Tisty.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct FileAdded {
    /// How it ended.
    pub answer: Outcome,
    /// The file, to name it in the other calls. What the plugin brought it may see with files.attached though nothing uses it yet.
    pub things: Vec<Thing>,
    /// The Markdown that shows it in a document, or null when it was not kept.
    pub cite: Option<String>,
}

impl Call for PlacesAsk {
    const NAME: &'static str = "places.ask";
    type Value = PlacesChosen;
}

impl Call for PlacesList {
    const NAME: &'static str = "places.list";
    type Value = Listed<PlaceCard>;
}

impl Call for FilesList {
    const NAME: &'static str = "files.list";
    type Value = Listed<FileCard>;
}

impl Call for FilesRead {
    const NAME: &'static str = "files.read";
    type Value = FileRead;
}

impl Call for FilesAdd {
    const NAME: &'static str = "files.add";
    type Value = FileAdded;
}

#[cfg(feature = "contract")]
pub(super) mod told;
