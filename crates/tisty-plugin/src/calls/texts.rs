use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use super::things::{LONGEST_LOOSE, Opened};
use super::{Call, Text};
use crate::family::{Family, asks, reads};

/// The most of a drawing: past it the text is to be cut in several.
pub const MOST_DRAWN_CHARACTERS: usize = 8_000_000;

pub const FAMILY: Family = Family {
    permissions: &[],
    doors: &[
        reads("texts.draw", &[]).outside().ready(),
        asks("texts.openLink", &["ui.open"]).ready(),
    ],
};

// A text comes from wherever the plugin had it, so its lines may end as Windows ends them.
fn in_lines<'de, D: Deserializer<'de>>(from: D) -> Result<Text<LONGEST_LOOSE>, D::Error> {
    let said = String::deserialize(from)?.replace("\r\n", "\n");
    Text::deserialize(serde::de::value::StringDeserializer::<D::Error>::new(said))
        .map_err(D::Error::custom)
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TextsDraw {
    /// The Markdown to draw, as a document of Tisty writes it.
    #[serde(deserialize_with = "in_lines")]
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
    #[serde(deserialize_with = "in_lines")]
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
