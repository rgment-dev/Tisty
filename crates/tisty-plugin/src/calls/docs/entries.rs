use serde::Serialize;

use super::Body;
#[cfg(tisty_flag = "plugin_api_next")]
use super::IdeaMark;

#[cfg(all(feature = "contract", not(tisty_flag = "plugin_api_next")))]
const NAMES: &str = "What names it while print stays the same.";
#[cfg(all(feature = "contract", tisty_flag = "plugin_api_next"))]
const NAMES: &str = "What names it. For a plugin made for 1.1 it goes on naming it when it moves, when it is changed and when the rest of the document changes, and never names another. For one made for 1.0, only while print stays the same.";

#[derive(Debug, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "The entries of a document, in the order it has them.")
)]
pub struct DocEntries {
    #[cfg_attr(feature = "contract", schemars(description = "What this page holds."))]
    pub items: Vec<DocEntry>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What to send back as after for the entries that follow, or null when these are the last."
        )
    )]
    pub next: Option<String>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What the whole document says now, in one mark, the same docs.get gives. When it changes from one page to the next, the document changed: start again."
        )
    )]
    pub print: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(
        description = "One entry of a document: a day in a type written by days, a note in the sheet of ideas or in a document seen as notes, and in any other what goes from a heading to the next one, whatever their levels."
    )
)]
pub struct DocEntry {
    #[cfg_attr(
        feature = "contract",
        schemars(description = NAMES)
    )]
    pub entry: String,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Its heading, or null for what the document says before the first one. The title of the document is no heading."
        )
    )]
    pub heading: Option<String>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "How deep its heading is, from 1 to 6, or null: it has none, or it is the first line of a note.",
            range(min = 1, max = 6)
        )
    )]
    pub level: Option<u8>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The day it is, as 2026-12-21, in a type written by days, or null. Two entries may be the same day."
        )
    )]
    pub day: Option<String>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What it holds, in order. An entry with nothing under its heading has none."
        )
    )]
    pub pieces: Vec<DocPiece>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Names what this entry says, heading and all, whatever the rest of the document says. Null for a plugin made for 1.0.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub print: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "One piece of an entry.")
)]
pub struct DocPiece {
    #[cfg_attr(
        feature = "contract",
        schemars(description = NAMES)
    )]
    pub entry: String,
    #[cfg_attr(feature = "contract", schemars(description = "What it is."))]
    pub kind: PieceKind,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What it says, in Markdown. A signed piece starts with the line that signs it; a note comes without the marks that make it one."
        )
    )]
    pub text: Body,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Who signed it, in a signed piece, or null.")
    )]
    pub via: Option<String>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "When it was written, as 2026-12-21 18:08 on the clock of whoever wrote it, in a signed piece or a note that says so, or null."
        )
    )]
    pub at: Option<String>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Names what this piece says, whatever the rest of the document says. Null for a plugin made for 1.0.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub print: Option<String>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What the first line of a note says when it names no date, colour or side, or null. For a plugin made for 1.0 the text begins with it too.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub title: Option<String>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The colour a note names, or null.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub hue: Option<NoteHue>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The mark an assistant left on a note, waiting for the person, or null.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub mark: Option<IdeaMark>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "What a piece of an entry is.")
)]
pub enum PieceKind {
    #[cfg_attr(feature = "contract", schemars(description = "Words of the document."))]
    Words,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Words an assistant or a plugin signed, in a type written by days. They go on to the next one signed, the next note or the end of the day."
        )
    )]
    Signed,
    #[cfg_attr(feature = "contract", schemars(description = "A short note."))]
    Note,
}

/// The colour of the paper of a note.
#[cfg(tisty_flag = "plugin_api_next")]
#[derive(Debug, Clone, Copy, serde::Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub enum NoteHue {
    Pink,
    Coral,
    Orange,
    Yellow,
    Lime,
    Green,
    Teal,
    Cyan,
    Blue,
    Lavender,
    Violet,
    Magenta,
}
