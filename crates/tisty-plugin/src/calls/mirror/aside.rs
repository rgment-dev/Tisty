use serde::{Deserialize, Serialize};

use super::LONGEST_AT;
use crate::calls::things::{Outcome, Settled, Thing};
use crate::calls::{Call, Listed, Maybe, Text};

pub const LONGEST_ASIDE: usize = 64;
pub const LONGEST_SAYS: usize = 20_000;
pub const MOST_ASIDE: usize = 200;

/// Which piece of a file can be set aside.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum AsideKind {
    /// One line of a text.
    Line,
    /// One item of a list in a JSON file.
    Item,
}

/// Where the piece is looked for.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct AsidePart {
    /// Which piece.
    pub kind: AsideKind,
    /// Where it is: the path of the list, with dots, or what the line starts with.
    pub at: Text<LONGEST_AT>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FilesSetAside {
    /// The file, in a folder the person gave for good to write in.
    pub of: Thing,
    /// Where the piece is looked for.
    pub part: AsidePart,
    /// The whole piece as files.read gives it, with its passwords and keys covered. An item is told by what it says, whatever its blanks.
    pub says: Text<LONGEST_SAYS>,
}

/// What came of setting a piece aside.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct FileSetAside {
    /// How it ended.
    pub answer: Outcome,
    /// What files.putBack takes to give it back, or null when they said no.
    pub aside: Option<String>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FilesPutBack {
    /// What files.setAside or files.listAside gave.
    pub aside: Text<LONGEST_ASIDE>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FilesForgetAside {
    /// What files.setAside or files.listAside gave.
    pub aside: Text<LONGEST_ASIDE>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FilesListAside {
    /// What next said, for the page that follows.
    #[serde(default)]
    pub after: Maybe<Text<LONGEST_ASIDE>>,
}

/// A piece of a file that is set aside on this computer.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct AsideCard {
    /// What files.putBack takes to give it back.
    pub aside: String,
    /// The file it came from.
    pub of: Thing,
    /// Where it was looked for.
    pub part: AsidePart,
    /// What it says, with its passwords and keys covered, or null when the plugin may not read that place.
    pub says: Option<String>,
    /// When it was set aside, in UTC.
    pub aside_at: String,
    /// When it was set aside, in the person's language.
    pub aside_said: String,
}

impl Call for FilesSetAside {
    const NAME: &'static str = "files.setAside";
    type Value = FileSetAside;
}

impl Call for FilesPutBack {
    const NAME: &'static str = "files.putBack";
    type Value = Settled;
}

impl Call for FilesForgetAside {
    const NAME: &'static str = "files.forgetAside";
    type Value = Settled;
}

impl Call for FilesListAside {
    const NAME: &'static str = "files.listAside";
    type Value = Listed<AsideCard>;
}

#[cfg(feature = "contract")]
pub(in crate::calls) mod told;
