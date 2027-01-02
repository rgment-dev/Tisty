use serde::Deserialize;

use super::docs::{LONGEST_DOC_ID, LONGEST_ENTRY};
use super::things::{FieldValue, LONGEST_TAG, MOST_TAGS, Named, Settled};
use super::{Call, Change, Few, Id, Line, Maybe, Text};
use crate::bridge::ADD;
use crate::family::{Family, narrowed, writes};
use crate::permission::{Class, Narrowing};

pub const MOST_MOVED: usize = 50;
pub const MOST_FIELDED: usize = 200;
pub const LONGEST_FOLDER: usize = 200;
pub const LONGEST_HUE: usize = 40;

const ORGANIZE: &str = "docs.organize";
const WRITE: &str = "docs.write";

pub const FAMILY: Family = Family {
    permissions: &[
        narrowed(ADD, Class::Medium, Narrowing::OptionalFolder).ready(),
        narrowed(ORGANIZE, Class::Medium, Narrowing::OptionalFolder).ready(),
    ],
    doors: &[
        writes("docs.setFields", &[ORGANIZE])
            .may(&["reviews.propose"])
            .ready(),
        writes("docs.move", &[ORGANIZE])
            .may(&["docs.locked", "reviews.propose"])
            .ready(),
        writes("docs.createFolder", &[ORGANIZE]).ready(),
        writes("docs.removeEntries", &[WRITE]).ready(),
    ],
};

/// Which header of a document.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Header {
    /// The one of the document, which is made when it has none.
    #[default]
    Document,
    /// The one its words begin with, under that of the document. In a document for assistants it is made when they begin with none that is read, and in any other it is never made.
    Words,
}

/// What changes in one document.
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FieldsOf {
    /// The id of the document, as docs.list gives it.
    pub id: Text<LONGEST_DOC_ID>,
    /// The print docs.get or the last write gave: it changes only while it still names what the document says. Left out, whatever it says now.
    #[serde(default)]
    pub print: Maybe<String>,
    /// Which header the fields are in. Left out, that of the document.
    #[serde(default)]
    pub header: Maybe<Header>,
    /// What each field is to say, by its name, or null to take it out. Those left out stay.
    #[serde(default)]
    pub fields: Maybe<Named<Option<FieldValue>>>,
    /// The tags to put on it, without #.
    #[serde(default)]
    pub add_tags: Maybe<Few<Line<LONGEST_TAG>, MOST_TAGS>>,
    /// The tags to take off it, without #. One written in its words cannot be taken off, and naming it refuses the whole call.
    #[serde(default)]
    pub remove_tags: Maybe<Few<Line<LONGEST_TAG>, MOST_TAGS>>,
    /// The id of the folder it goes in, or null for none. Left out, it stays where it is, save a document for an assistant that stands in the folder of that assistant on this computer: when its header names another one, it goes to the folder of that other one, unless another document for an assistant that the call does not name would go along. A document for assistants goes only in a folder of theirs for the computer its header says, or for all of them.
    #[serde(default)]
    #[cfg_attr(feature = "contract", schemars(with = "Option<Id>"))]
    pub folder: Change<Id>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocsSetFields {
    /// The documents and what changes in each. All of them change, or none.
    pub items: Few<FieldsOf, MOST_FIELDED>,
    /// Whether only to tell if it can be done, with nothing written.
    #[serde(default)]
    pub r#try: Maybe<bool>,
    /// For a document for assistants, whether to go on where a file it would reach already says something else. That file is left as it is and waits for the person. Left out, the call answers unfit. A try does not tell.
    #[serde(default)]
    pub leave_taken: Maybe<bool>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DocsMove {
    /// The ids of the documents, as docs.list gives them.
    pub ids: Few<Text<LONGEST_DOC_ID>, MOST_MOVED>,
    /// The id of the folder they go in, or null for none. Left out, they stay where they are.
    #[serde(default)]
    #[cfg_attr(feature = "contract", schemars(with = "Option<Id>"))]
    pub folder: Change<Id>,
    /// The id of the document they go right before, in the order the person sees. Left out, they keep their order.
    #[serde(default)]
    pub before: Maybe<Text<LONGEST_DOC_ID>>,
    /// Whether to put them away in the archive, or take them out of it. Left out, neither.
    #[serde(default)]
    pub archived: Maybe<bool>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DocsCreateFolder {
    /// What it is called.
    pub name: Line<LONGEST_FOLDER>,
    /// The id of the folder it goes in. Left out, it is in none.
    #[serde(default)]
    pub folder: Maybe<Id>,
    /// One of the icons Tisty draws for a folder.
    #[serde(default)]
    pub icon: Maybe<Text<LONGEST_HUE>>,
    /// One of the hues Tisty has for a folder.
    #[serde(default)]
    pub hue: Maybe<Text<LONGEST_HUE>>,
}

/// One entry, as it was when the plugin read it.
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct EntryRead {
    /// The entry or the piece, as docs.listEntries names it.
    pub entry: Text<LONGEST_ENTRY>,
    /// Its print, or that of the document, as docs.listEntries or the last write gave it: it goes only while it still names what it says.
    pub print: String,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DocsRemoveEntries {
    /// The id of the document, as docs.list gives it.
    pub id: Text<LONGEST_DOC_ID>,
    /// What goes. All of them go, or none.
    pub entries: Few<EntryRead, MOST_MOVED>,
}

impl Call for DocsRemoveEntries {
    const NAME: &'static str = "docs.removeEntries";
    type Value = Settled;
}

impl Call for DocsSetFields {
    const NAME: &'static str = "docs.setFields";
    type Value = Settled;
}

impl Call for DocsMove {
    const NAME: &'static str = "docs.move";
    type Value = Settled;
}

impl Call for DocsCreateFolder {
    const NAME: &'static str = "docs.createFolder";
    type Value = Settled;
}

#[cfg(feature = "contract")]
pub(super) mod told;
