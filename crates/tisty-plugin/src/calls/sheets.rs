use serde::Serialize;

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
