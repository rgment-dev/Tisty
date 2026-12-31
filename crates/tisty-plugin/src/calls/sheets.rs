use serde::Serialize;

#[cfg(tisty_flag = "plugin_api_next")]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(
    feature = "contract",
    derive(serde::Deserialize, schemars::JsonSchema),
    schemars(description = "The document a page is of.")
)]
#[serde(deny_unknown_fields)]
pub struct SheetParent {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the document.")
    )]
    pub id: String,
    #[cfg_attr(
        feature = "contract",
        schemars(
            with = "super::Change<String>",
            description = "Its title, or null when it has none."
        )
    )]
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "contract", derive(serde::Deserialize, schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SheetChanged {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the document.")
    )]
    pub doc: String,
    #[cfg_attr(
        feature = "contract",
        schemars(
            with = "super::Change<String>",
            description = "Its title, or null when it has none."
        )
    )]
    pub title: Option<String>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            with = "super::Change<String>",
            description = "The title of the document it is a page of, or null when it is of none the plugin reads."
        )
    )]
    pub page_of_title: Option<String>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            with = "super::Maybe<SheetParent>",
            description = "The document it is a page of. Left out when it is of none the plugin reads.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub parent: Option<SheetParent>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            with = "super::Maybe<String>",
            description = "The day of the entry the person would write now. It comes only on the page of this month of a document of the type of Tisty written by days, and docs.listEntries gives it with that date once it is written. Left out on any other page, and in a type of a plugin.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub current: Option<String>,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Today, as the person's computer has it, such as 2026-10-04.")
    )]
    pub today: String,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Whether the plugin may write in it now.")
    )]
    pub writable: bool,
}

#[cfg(feature = "contract")]
mod told;
#[cfg(feature = "contract")]
pub use told::SheetHold;
