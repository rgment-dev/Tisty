use serde::Deserialize;

use super::docs::LONGEST_DOC_ID;
use super::things::{FieldValue, LONGEST_TAG, MOST_TAGS, Named, Settled};
use super::{Call, Change, Few, Id, Line, Maybe, Text};
use crate::family::{Family, narrowed, writes};
use crate::permission::{Class, Narrowing};

pub const MOST_MOVED: usize = 50;
pub const LONGEST_FOLDER: usize = 200;
pub const LONGEST_HUE: usize = 40;

const ADD: &str = "docs.add";
const ORGANIZE: &str = "docs.organize";

pub const FAMILY: Family = Family {
    permissions: &[
        narrowed(ADD, Class::Medium, Narrowing::OptionalFolder),
        narrowed(ORGANIZE, Class::Medium, Narrowing::OptionalFolder),
    ],
    doors: &[
        writes("docs.setFields", &[ORGANIZE]),
        writes("docs.move", &[ORGANIZE]),
        writes("docs.createFolder", &[ORGANIZE]),
    ],
};

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocsSetFields {
    /// The id of the document, as docs.list gives it.
    pub id: Text<LONGEST_DOC_ID>,
    /// What each field is to say, by its name, or null to take it out. Those left out stay.
    #[serde(default)]
    pub fields: Maybe<Named<Option<FieldValue>>>,
    /// The tags to put on it, without #.
    #[serde(default)]
    pub add_tags: Maybe<Few<Line<LONGEST_TAG>, MOST_TAGS>>,
    /// The tags to take off it, without #.
    #[serde(default)]
    pub remove_tags: Maybe<Few<Line<LONGEST_TAG>, MOST_TAGS>>,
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
