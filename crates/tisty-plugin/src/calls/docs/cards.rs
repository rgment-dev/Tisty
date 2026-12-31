use serde::{Deserialize, Serialize};

use crate::calls::Answer;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::calls::things::FieldsRead;

#[cfg(feature = "contract")]
use super::LONGEST_BODY;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "A document, without its words.")
)]
pub struct DocCard {
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The id of the document, the same the links and the other calls name it by."
        )
    )]
    pub id: String,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Its title, or null when it has none.")
    )]
    pub title: Option<String>,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the folder it is in, or null when it is loose.")
    )]
    pub folder: Option<String>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The id of the document it is a page of, or null: it is none's, or the plugin may not read that one."
        )
    )]
    pub page_of: Option<String>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "One of doc, diary and ideas, or the plugin's own type as it declared it. Another plugin's reads doc."
        )
    )]
    pub kind: String,
    #[cfg_attr(feature = "contract", schemars(description = "Its tags."))]
    pub tags: Vec<String>,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The language it is written in, or null when it says none.")
    )]
    pub language: Option<String>,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "When it was made, or null when that is not known.")
    )]
    pub created_at: Option<String>,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "When it was last written, or null when that is not known.")
    )]
    pub changed_at: Option<String>,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Whether it is locked, by itself or by what holds it.")
    )]
    pub locked: bool,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Whether it is archived, by itself or by what holds it.")
    )]
    pub archived: bool,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Whether an assistant left a mark on it that waits for the person."
        )
    )]
    pub flagged: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "Words that may be cut.")
)]
pub struct Body {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The words, up to 200,000 characters.", length(max = LONGEST_BODY))
    )]
    pub text: String,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Whether there was more than fits.")
    )]
    pub cut: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "Why an assistant left a mark, waiting for the person.")
)]
pub struct IdeaMark {
    #[cfg_attr(feature = "contract", schemars(description = "When it was left."))]
    pub at: String,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "What the assistant said.")
    )]
    pub said: String,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The name of the assistant that left it, as the person reads it, or null."
        )
    )]
    pub via: Option<String>,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Why it should go, or null when the assistant did not say.")
    )]
    pub reason: Option<IdeaReason>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What holds it now, for one that is duplicate, moved or superseded, or null."
        )
    )]
    pub instead: Option<IdeaInstead>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "Why an idea should go.")
)]
pub enum IdeaReason {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "It says the same as another.")
    )]
    Duplicate,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "It is somewhere else now.")
    )]
    Moved,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Another took its place.")
    )]
    Superseded,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "What it says is not so.")
    )]
    Wrong,
    #[cfg_attr(feature = "contract", schemars(description = "Its time has passed."))]
    Obsolete,
    #[cfg_attr(feature = "contract", schemars(description = "It was only a jotting."))]
    Scratch,
}

impl IdeaReason {
    /// None for a word a later Tisty wrote in the log.
    pub fn named(said: &str) -> Option<Self> {
        match said {
            "duplicate_of" => Some(Self::Duplicate),
            "moved" => Some(Self::Moved),
            "superseded" => Some(Self::Superseded),
            "wrong" => Some(Self::Wrong),
            "obsolete" => Some(Self::Obsolete),
            "scratch" => Some(Self::Scratch),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "What holds now what an idea said.")
)]
pub struct IdeaInstead {
    #[cfg_attr(feature = "contract", schemars(description = "What it is."))]
    pub kind: InsteadKind,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Its id, as tasks.get or docs.get takes it. It may be gone, or out of reach."
        )
    )]
    pub id: String,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The heading of the idea in that document, or null for all of it.")
    )]
    pub heading: Option<String>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What it is called, or null when it has no title or gone is true.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub title: Option<String>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Whether the plugin cannot find it: it is there no longer, or it is out of its reach.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub gone: bool,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "What a mark points to.")
)]
pub enum InsteadKind {
    #[cfg_attr(feature = "contract", schemars(description = "A task."))]
    Task,
    #[cfg_attr(feature = "contract", schemars(description = "A document."))]
    Doc,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "An idea with a mark on it.")
)]
pub struct MarkedIdea {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The heading of the idea.")
    )]
    pub heading: String,
    #[cfg_attr(feature = "contract", schemars(description = "What the idea says."))]
    pub text: String,
    #[cfg_attr(feature = "contract", schemars(description = "The mark on it."))]
    pub mark: IdeaMark,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "A document with its words.")
)]
pub struct DocRead {
    #[serde(flatten)]
    pub card: DocCard,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "What the document says, in Markdown.")
    )]
    pub body: Body,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What to send as after for the words that follow, or null when there are no more."
        )
    )]
    pub next: Option<String>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Names these exact words, for docs.update to change them only while they stand. Null when they are not the whole document."
        )
    )]
    pub print: Option<String>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The ideas on it an assistant left a mark on, waiting for the person."
        )
    )]
    pub ideas_flagged: Vec<MarkedIdea>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What the header of the document says, by the name of each field, as docs.setFields takes it. It is empty when there is no header, and null when Tisty cannot read it.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub fields: Option<FieldsRead>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What the header its words begin with says, under that of the document, or null when they begin with none Tisty reads.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub words_fields: Option<FieldsRead>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "A folder of documents.")
)]
pub struct FolderCard {
    #[cfg_attr(feature = "contract", schemars(description = "The id of the folder."))]
    pub id: String,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Its name, as the person sees it.")
    )]
    pub name: String,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The id of the folder it is in, or null: it is in none, or in one out of reach."
        )
    )]
    pub parent: Option<String>,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The name of its icon, or null.")
    )]
    pub icon: Option<String>,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The name of its colour, or null.")
    )]
    pub color: Option<String>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Whether the person has the plugin show this very folder. What is under it goes with it.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub shown: bool,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Whose computer it is for, or null when it is not one of assistants.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub computer: Option<FolderOf>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "A document that was written.")
)]
pub struct DocWritten {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the document.")
    )]
    pub id: String,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Names what it says now, to send to docs.update.")
    )]
    pub print: String,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The entry that was written, or null when the call names none by an id that lasts.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub entry: Option<EntryNow>,
}

/// What became of a document the person may have to be shown before it is written.
#[cfg(tisty_flag = "plugin_api_next")]
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct DocAgreed {
    /// Done once it was written, or once a try told it may be. Only a document for assistants may end otherwise: waiting when it is left for the person, and declined when they said no.
    #[cfg_attr(feature = "contract", schemars(extend("x-tisty-since" = "1.1")))]
    pub answer: crate::calls::things::Outcome,
    /// The id of the document. Empty when none was made.
    pub id: String,
    /// Names what it says now, to send to docs.update. Empty when nothing was written.
    pub print: String,
    /// With try, each file of its own the document would go to, among those in places the plugin reads. Empty otherwise.
    #[cfg_attr(feature = "contract", schemars(extend("x-tisty-since" = "1.1")))]
    pub things: Vec<crate::calls::things::Thing>,
    /// Always null in these two calls.
    #[cfg_attr(feature = "contract", schemars(extend("x-tisty-since" = "1.1")))]
    pub entry: Option<EntryNow>,
    /// The name of what waits, as reviews.list gives it, or null when nothing does.
    #[cfg_attr(feature = "contract", schemars(extend("x-tisty-since" = "1.1")))]
    pub review: Option<String>,
}

/// Whose computer what a folder of assistants holds is for.
#[cfg(tisty_flag = "plugin_api_next")]
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum FolderOf {
    /// This one.
    This,
    /// Another of the person's, which is never named. What it holds is only read here.
    Other,
    /// None in particular.
    Everyone,
}

/// An entry as it is after a write.
#[cfg(tisty_flag = "plugin_api_next")]
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct EntryNow {
    /// What names it, as docs.listEntries does.
    pub entry: String,
    /// Names what it says now.
    pub print: String,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "What an entry becomes when it is moved.")
)]
#[serde(rename_all = "kebab-case")]
pub enum EntryGoes {
    #[cfg_attr(feature = "contract", schemars(description = "A task."))]
    Task,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "A note at the end of another document.")
    )]
    Doc,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "A note under today in the diary.")
    )]
    Diary,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "Where an entry went.")
)]
pub struct EntryMoved {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the task or of the document that has it now.")
    )]
    pub id: String,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Whether it was taken off where it was. When false, that document changed or was being written meanwhile, and the entry is in both: do not move it again."
        )
    )]
    pub removed: bool,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The title of the task it became, once Tisty read the days and tags in its words, or null when it went elsewhere."
        )
    )]
    pub title: Option<String>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What the document it was on says now, in one mark, for the next call.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub print: String,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The entry in its new place, or null when it went elsewhere.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub entry: Option<EntryNow>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "How it ended when the person was asked to take an entry out.")
)]
pub struct EntryDeleted {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Whether the entry went.")
    )]
    pub answer: Answer,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The print that names the document now, for the next call. The one asked with when nothing went."
        )
    )]
    pub print: String,
}
