use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "The kinds of file a plugin may save: none that a system runs.")
)]
#[serde(rename_all = "lowercase")]
pub enum SaveKind {
    #[cfg_attr(
        all(feature = "contract", tisty_flag = "plugin_api_next"),
        schemars(description = "An image: painted from an SVG, or as it is in bytes.")
    )]
    Png,
    #[cfg_attr(
        all(feature = "contract", tisty_flag = "plugin_api_next"),
        schemars(description = "An image on white: painted from an SVG, or as it is in bytes.")
    )]
    Jpg,
    #[cfg_attr(
        all(feature = "contract", tisty_flag = "plugin_api_next"),
        schemars(description = "A drawing, without what it could run or fetch.")
    )]
    Svg,
    #[cfg_attr(
        all(feature = "contract", tisty_flag = "plugin_api_next"),
        schemars(description = "A table, with its columns apart by commas.")
    )]
    Csv,
    #[cfg_attr(
        all(feature = "contract", tisty_flag = "plugin_api_next"),
        schemars(description = "Words alone.")
    )]
    Txt,
    #[cfg_attr(
        all(feature = "contract", tisty_flag = "plugin_api_next"),
        schemars(description = "Words in Markdown.")
    )]
    Md,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(description = "An image, in bytes.", extend("x-tisty-since" = "1.1"))
    )]
    Gif,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(description = "An image, in bytes.", extend("x-tisty-since" = "1.1"))
    )]
    Webp,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Data, well formed.", extend("x-tisty-since" = "1.1"))
    )]
    Json,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(description = "A calendar.", extend("x-tisty-since" = "1.1"))
    )]
    Ics,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(description = "An outline, as the readers of feeds share.", extend("x-tisty-since" = "1.1"))
    )]
    Opml,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(description = "A page. One that runs anything or brings anything from outside is refused: its images and fonts go inside it. A link the person follows stays, and a form sends nothing.", extend("x-tisty-since" = "1.1"))
    )]
    Html,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Several files, in bytes. Tisty looks into each one, and refuses it whole for one that could run or that it does not know.", extend("x-tisty-since" = "1.1"))
    )]
    Zip,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(description = "A book, in bytes, looked into as a zip.", extend("x-tisty-since" = "1.1"))
    )]
    Epub,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(description = "A workbook, in bytes, looked into as a zip: with no macros and nothing brought from outside.", extend("x-tisty-since" = "1.1"))
    )]
    Xlsx,
}

impl SaveKind {
    pub fn ending(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpg => "jpg",
            Self::Svg => "svg",
            Self::Csv => "csv",
            Self::Txt => "txt",
            Self::Md => "md",
            #[cfg(tisty_flag = "plugin_api_next")]
            Self::Gif => "gif",
            #[cfg(tisty_flag = "plugin_api_next")]
            Self::Webp => "webp",
            #[cfg(tisty_flag = "plugin_api_next")]
            Self::Json => "json",
            #[cfg(tisty_flag = "plugin_api_next")]
            Self::Ics => "ics",
            #[cfg(tisty_flag = "plugin_api_next")]
            Self::Opml => "opml",
            #[cfg(tisty_flag = "plugin_api_next")]
            Self::Html => "html",
            #[cfg(tisty_flag = "plugin_api_next")]
            Self::Zip => "zip",
            #[cfg(tisty_flag = "plugin_api_next")]
            Self::Epub => "epub",
            #[cfg(tisty_flag = "plugin_api_next")]
            Self::Xlsx => "xlsx",
        }
    }
}
