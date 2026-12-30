use serde::Serialize;

#[derive(Debug, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "Entries of a document, drawn as Tisty draws its Markdown.")
)]
pub struct DocDrawn {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "What this answer holds, in the order it was asked for.")
    )]
    pub items: Vec<DrawnEntry>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What to send back as after, with the same entries, for what did not fit, or null when nothing is left."
        )
    )]
    pub next: Option<String>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What the whole document says now, in one mark, the same docs.get gives.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub print: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "One entry, or one piece of it, drawn.")
)]
pub struct DrawnEntry {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The entry or the piece, as it was asked for.")
    )]
    pub entry: String,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Each of its pieces in a section that names it in data-entry, without the heading. Still, with its pictures inside: no scripts, no addresses, and a number in data-link on each link."
        )
    )]
    pub html: String,
}
