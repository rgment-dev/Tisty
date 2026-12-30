use serde::{Deserialize, Serialize};

use super::things::{LONGEST_LOOSE, Opened};
use super::{Call, Text};
use crate::family::{Family, asks, reads};

/// The most of a drawing: past it the text is to be cut in several.
pub const MOST_DRAWN_CHARACTERS: usize = 8_000_000;

pub const FAMILY: Family = Family {
    permissions: &[],
    doors: &[
        reads("texts.draw", &[]).ready(),
        asks("texts.openLink", &["ui.open"]).ready(),
    ],
};

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TextsDraw {
    /// The Markdown to draw, as a document of Tisty writes it.
    pub text: Text<LONGEST_LOOSE>,
}

/// Words of the plugin, drawn.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct TextDrawn {
    /// Its HTML, ready to put on the page.
    pub html: String,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TextsOpenLink {
    /// The very text texts.draw was given.
    pub text: Text<LONGEST_LOOSE>,
    /// The number texts.draw gave the link, in its data-link.
    pub link: u32,
}

impl Call for TextsDraw {
    const NAME: &'static str = "texts.draw";
    type Value = TextDrawn;
}

impl Call for TextsOpenLink {
    const NAME: &'static str = "texts.openLink";
    type Value = Opened;
}

#[cfg(feature = "contract")]
pub(super) mod told;
