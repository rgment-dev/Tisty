use serde::{Deserialize, Serialize};

/// What a plugin may take out of the menu of a document it draws. Copying, exporting, locking, putting away, deleting,
/// going back to a version and seeing it as Markdown are not here, so no plugin keeps the words from the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum DocOption {
    NewPage,
    Move,
    Duplicate,
    Languages,
    Width,
}

#[cfg(feature = "contract")]
impl DocOption {
    pub(crate) const ALL: [Self; 5] = [
        Self::NewPage,
        Self::Move,
        Self::Duplicate,
        Self::Languages,
        Self::Width,
    ];
}

/// What a plugin may take out of the menus of a folder it keeps. Hiding it, putting it away and deleting it are not here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum FolderOption {
    NewDoc,
    NewFolder,
    Import,
    Rename,
    Move,
    Pack,
}

#[cfg(feature = "contract")]
impl FolderOption {
    pub(crate) const ALL: [Self; 6] = [
        Self::NewDoc,
        Self::NewFolder,
        Self::Import,
        Self::Rename,
        Self::Move,
        Self::Pack,
    ];
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Panel {
    Shown,
    #[default]
    Hidden,
}

#[cfg(feature = "contract")]
impl Panel {
    pub(crate) const ALL: [Self; 2] = [Self::Shown, Self::Hidden];
}

impl Panel {
    pub(crate) fn is_hidden(&self) -> bool {
        *self == Self::Hidden
    }
}
