use serde::Serialize;

use super::DocCard;
use crate::calls::things::FieldsRead;

/// The document another is a page of.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct DocAbove {
    /// Its id.
    pub id: String,
    /// Its title, or null when it has none.
    pub title: Option<String>,
    /// The language it is written in, or null when it says none.
    pub language: Option<String>,
}

/// A document of a list, with what its headers say when they are asked for.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct DocListed {
    #[serde(flatten)]
    pub card: DocCard,
    /// The document it is a page of, or null: it is none's, or the plugin may not read that one.
    #[cfg_attr(feature = "contract", schemars(extend("x-tisty-since" = "1.1")))]
    pub above: Option<DocAbove>,
    /// Where the person left it, from 0, among all the plugin reaches: of two in one folder, or two pages of one document, the lower is first in the sidebar. It tells nothing else, and changes as others move, come or go.
    #[cfg_attr(feature = "contract", schemars(extend("x-tisty-since" = "1.1")))]
    pub position: usize,
    /// What docs.get gives as fields, or null when they were not asked for or cannot be read now.
    #[cfg_attr(feature = "contract", schemars(extend("x-tisty-since" = "1.1")))]
    pub fields: Option<FieldsRead>,
    /// What docs.get gives as wordsFields, or null.
    #[cfg_attr(feature = "contract", schemars(extend("x-tisty-since" = "1.1")))]
    pub words_fields: Option<FieldsRead>,
}

/// Why nobody can tell whether a document meets a filter.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub enum ApartWhy {
    /// What it says cannot be read on this computer now.
    Unread,
    /// It says something beside does not name, or two things that cannot both be.
    Strange,
}

/// A document that may meet the filter, or may not.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct DocApart {
    /// Its id.
    pub id: String,
    /// Why it is not told.
    pub why: ApartWhy,
}

/// One page of the documents.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct DocsListed {
    /// What this page holds.
    pub items: Vec<DocListed>,
    /// What to send back as after for the page that follows, or null when this is the last.
    pub next: Option<String>,
    /// Those of this page nobody can tell yet if every takes in. They have not left it.
    #[cfg_attr(feature = "contract", schemars(extend("x-tisty-since" = "1.1")))]
    pub apart: Vec<DocApart>,
}
