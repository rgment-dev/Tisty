use serde::Deserialize;

use super::{Call, Few, Id, Listed, Mark, Maybe, Text};
#[cfg(tisty_flag = "plugin_api_next")]
use super::{Change, Line};

pub mod cards;
mod cutting;
pub mod drawn;
pub mod entries;
#[cfg(tisty_flag = "plugin_api_next")]
pub mod listed;

pub use cards::{
    Body, DocCard, DocRead, DocWritten, EntryDeleted, EntryGoes, EntryMoved, FolderCard,
    IdeaInstead, IdeaMark, IdeaReason, InsteadKind, MarkedIdea,
};
#[cfg(tisty_flag = "plugin_api_next")]
pub use cards::{DocAgreed, EntryNow, FolderOf};
pub use cutting::{cut, cut_at, cut_from};
pub use drawn::{DocDrawn, DrawnEntry};
#[cfg(tisty_flag = "plugin_api_next")]
pub use entries::NoteHue;
pub use entries::{DocEntries, DocEntry, DocPiece, PieceKind};
#[cfg(tisty_flag = "plugin_api_next")]
pub use listed::{ApartWhy, DocAbove, DocApart, DocListed, DocsListed};

pub const LONGEST_BODY: usize = 200_000;
pub const MOST_BYTES: u64 = 500 * 1024;
pub const LONGEST_DOC_ID: usize = 200;
pub const LONGEST_NAME: usize = 200;
pub const MOST_ENTRIES: usize = 200;
pub const LONGEST_ENTRY: usize = 20;
pub const MOST_DRAWN: usize = 20;
pub const MOST_DRAWN_CHARACTERS: usize = 8_000_000;
pub const DRAWN_WITHIN_MS: u64 = 30_000;

#[cfg(all(feature = "contract", not(tisty_flag = "plugin_api_next")))]
const CHANGES_WHILE: &str = "The print docs.listEntries or the last write gave: the entry changes only while it still names what the document says.";
#[cfg(all(feature = "contract", tisty_flag = "plugin_api_next"))]
const CHANGES_WHILE: &str = "The print of the entry, or that of the document, as docs.listEntries or the last write gave it: the entry changes only while it still names what it says.";
#[cfg(all(feature = "contract", not(tisty_flag = "plugin_api_next")))]
const GOES_WHILE: &str = "The print docs.listEntries or the last write gave: the entry goes only while it still names what the document says.";
#[cfg(all(feature = "contract", tisty_flag = "plugin_api_next"))]
const GOES_WHILE: &str = "The print of the entry, or that of the document, as docs.listEntries or the last write gave it: the entry goes only while it still names what it says.";

#[cfg(all(feature = "contract", not(tisty_flag = "plugin_api_next")))]
const MOVES_WHILE: &str = "The print docs.get or the last write gave: the entry goes only while it still names what the document says.";
#[cfg(all(feature = "contract", tisty_flag = "plugin_api_next"))]
const MOVES_WHILE: &str = "The print docs.get or the last write gave, or that of the entry when entry names it: the entry goes only while it still names what it says.";

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DocsList {
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The id of a folder, for the documents in it and in those below it."
        )
    )]
    pub folder: Maybe<Id>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Only those that meet it. Left out, all of them.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub every: Maybe<Box<super::things::Filter>>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Whether each comes with what its headers say. Left out, without it.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub fields: Maybe<bool>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(description = "What next said, for the page that follows.")
    )]
    pub after: Maybe<Text<LONGEST_DOC_ID>>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DocsGet {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the document, as docs.list gives it.")
    )]
    pub id: Text<LONGEST_DOC_ID>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(description = "What next said, to go on from where the last answer was cut.")
    )]
    pub after: Maybe<Mark>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DocsListEntries {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the document, as docs.list gives it.")
    )]
    pub id: Text<LONGEST_DOC_ID>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(description = "What next said, for the entries that follow.")
    )]
    pub after: Maybe<Mark>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DocsDraw {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the document, as docs.list gives it.")
    )]
    pub id: Text<LONGEST_DOC_ID>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The print docs.listEntries gave: the entries are drawn only while it still names what the document says."
        )
    )]
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    pub print: String,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The print docs.listEntries gave: the entries are drawn only while it still names what the document says. Left out, as they are now."
        )
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub print: Maybe<String>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Which entries or pieces, as docs.listEntries names them, or nothing for every entry."
        )
    )]
    pub entries: Maybe<Few<Text<LONGEST_ENTRY>, MOST_ENTRIES>>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(description = "What next said, with the same entries, for what did not fit.")
    )]
    pub after: Maybe<Mark>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DocsListFolders {}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DocsOpenLink {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the document, as docs.list gives it.")
    )]
    pub id: Text<LONGEST_DOC_ID>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The print docs.draw or docs.get gave: the link opens only while it still names what the document says."
        )
    )]
    pub print: String,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The number docs.draw gave the link, valid while print is.")
    )]
    pub link: u32,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DocsUpdate {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the document, as docs.list gives it.")
    )]
    pub id: Text<LONGEST_DOC_ID>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The print docs.get or the last write gave: the text goes in only while it still names what the document says."
        )
    )]
    pub print: String,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What the whole document is to say, in Markdown.",
            length(min = 1)
        )
    )]
    pub text: String,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DocsAppend {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the document, as docs.list gives it.")
    )]
    pub id: Text<LONGEST_DOC_ID>,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "What to add at its end, in Markdown.", length(min = 1))
    )]
    pub text: String,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DocsAddEntry {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The type that takes the entry, such as diary or ideas.")
    )]
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    pub kind: Text<LONGEST_NAME>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The type that takes the entry. Left out, doc says where it goes.")
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub kind: Maybe<Text<LONGEST_NAME>>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The id of the document that takes it, as docs.list gives it, in place of kind.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub doc: Maybe<Text<LONGEST_DOC_ID>>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What goes over it in that document: the heading of a section, which always has one, or the title of a note. A note with none says when it was added, as those Tisty adds.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub heading: Maybe<Line<LONGEST_NAME>>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The colour of the note. Left out, one Tisty picks when the note says when it was added, and none otherwise.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub hue: Maybe<NoteHue>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The entry of that document it goes right before, by the id that lasts, or null for the end. Left out, the end.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub before: Change<Text<LONGEST_ENTRY>>,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "What the entry says.", length(min = 1))
    )]
    pub text: String,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "How to name the document of a type written by entries, if there is none yet. Such a type always asks for it."
        )
    )]
    pub title: Maybe<Text<LONGEST_NAME>>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "In a type written by days, whether it is a short note stuck beside the day and not words of the day."
        )
    )]
    pub note: bool,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocsCreate {
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What the document says, in Markdown. Its first heading is its title.",
            length(min = 1)
        )
    )]
    pub text: String,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the folder it goes in. Left out, it is loose.")
    )]
    pub folder: Maybe<Id>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "For a document for assistants, whether to go on where a file it would reach already says something else. That file is left as it is and waits for the person. Left out, the call answers unfit.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub leave_taken: Maybe<bool>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Whether only to tell if these words may be made a document and where they would go, with nothing made and nobody asked. It never tells of a file or a document already there, so the call itself may still answer unfit.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub r#try: Maybe<bool>,
}

#[cfg(tisty_flag = "plugin_api_next")]
impl DocsCreate {
    pub fn only_tries(&self) -> bool {
        self.r#try.0 == Some(true)
    }
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DocsUnflag {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the document, as docs.list gives it.")
    )]
    pub doc: Text<LONGEST_DOC_ID>,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The heading of the idea, as ideasFlagged gives it.")
    )]
    pub heading: String,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "What the idea says, as ideasFlagged gives it.")
    )]
    pub text: String,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DocsMoveEntry {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the document the entry is on, as docs.list gives it.")
    )]
    pub doc: Text<LONGEST_DOC_ID>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = MOVES_WHILE
        )
    )]
    pub print: String,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The heading of the entry, as the document writes it.")
    )]
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    pub heading: String,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The heading of the entry, as the document writes it. Left out, entry names it."
        )
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub heading: Maybe<String>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The entry or the note, by the id that lasts docs.listEntries gives, in place of heading and text.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub entry: Maybe<Text<LONGEST_ENTRY>>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "With no kind, the entry it goes right before, by the id that lasts, or null for the end: of the document, or of its entry for a note among the words of one. Left out, the end.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub before: Change<Text<LONGEST_ENTRY>>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What the entry says, to tell which one when several have that heading. Not needed when it is the only one."
        )
    )]
    pub text: Maybe<String>,
    #[cfg_attr(feature = "contract", schemars(description = "What it becomes."))]
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    pub kind: EntryGoes,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What it becomes. Left out, it stays in its document and changes its place there."
        )
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub kind: Maybe<EntryGoes>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The id of the document it goes to, which kind doc always asks for, or of the list a task goes in. For the diary, the day it goes to, as 2026-12-21, or nothing for today."
        )
    )]
    pub to: Maybe<Text<LONGEST_DOC_ID>>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DocsUpdateEntry {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the document, as docs.list gives it.")
    )]
    pub id: Text<LONGEST_DOC_ID>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = CHANGES_WHILE
        )
    )]
    pub print: String,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The entry or the piece, as docs.listEntries names it.")
    )]
    pub entry: Text<LONGEST_ENTRY>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What it is to say, in Markdown, without its heading. Of a note, without its first line.",
            length(min = 1)
        )
    )]
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    pub text: String,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What it is to say, in Markdown, without its heading. Of a note, without its first line, and only a note may be left empty. Left out, its words stay."
        )
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub text: Maybe<String>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The colour of a note, or null for none. Left out, it stays.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub hue: Change<NoteHue>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Null takes off the mark an assistant left on a note. Left out, it stays.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub mark: Maybe<()>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocsDeleteEntry {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the document, as docs.list gives it.")
    )]
    pub id: Text<LONGEST_DOC_ID>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = GOES_WHILE
        )
    )]
    pub print: String,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The entry or the piece, as docs.listEntries names it.")
    )]
    pub entry: Text<LONGEST_ENTRY>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Whether the heading and the notes of a whole entry stay, and only its words go. Left out, they go too. A piece takes none."
        )
    )]
    pub keep_notes: Maybe<bool>,
}

impl Call for DocsList {
    const NAME: &'static str = "docs.list";
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    type Value = Listed<DocCard>;
    #[cfg(tisty_flag = "plugin_api_next")]
    type Value = DocsListed;
}

impl Call for DocsGet {
    const NAME: &'static str = "docs.get";
    type Value = DocRead;
}

impl Call for DocsListEntries {
    const NAME: &'static str = "docs.listEntries";
    type Value = DocEntries;
}

impl Call for DocsDraw {
    const NAME: &'static str = "docs.draw";
    type Value = DocDrawn;
}

impl Call for DocsListFolders {
    const NAME: &'static str = "docs.listFolders";
    type Value = Listed<FolderCard>;
}

impl Call for DocsOpenLink {
    const NAME: &'static str = "docs.openLink";
    type Value = ();
}

impl Call for DocsUpdate {
    const NAME: &'static str = "docs.update";
    type Value = DocWritten;
}

impl Call for DocsAppend {
    const NAME: &'static str = "docs.append";
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    type Value = DocWritten;
    #[cfg(tisty_flag = "plugin_api_next")]
    type Value = DocAgreed;
}

impl Call for DocsAddEntry {
    const NAME: &'static str = "docs.addEntry";
    type Value = DocWritten;
}

impl Call for DocsCreate {
    const NAME: &'static str = "docs.create";
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    type Value = DocWritten;
    #[cfg(tisty_flag = "plugin_api_next")]
    type Value = DocAgreed;
}

impl Call for DocsUnflag {
    const NAME: &'static str = "docs.unflag";
    type Value = DocWritten;
}

impl Call for DocsMoveEntry {
    const NAME: &'static str = "docs.moveEntry";
    type Value = EntryMoved;
}

impl Call for DocsUpdateEntry {
    const NAME: &'static str = "docs.updateEntry";
    type Value = DocWritten;
}

impl Call for DocsDeleteEntry {
    const NAME: &'static str = "docs.deleteEntry";
    type Value = EntryDeleted;
}

#[cfg(feature = "contract")]
mod told;
