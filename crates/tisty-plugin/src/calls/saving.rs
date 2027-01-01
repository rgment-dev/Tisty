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
        feature = "contract",
        schemars(description = "An image: painted from an SVG, or as it is in bytes.")
    )]
    Png,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "An image on white: painted from an SVG, or as it is in bytes.")
    )]
    Jpg,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "A drawing, without what it could run or fetch.")
    )]
    Svg,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "A table, with its columns apart by commas.")
    )]
    Csv,
    #[cfg_attr(feature = "contract", schemars(description = "Words alone."))]
    Txt,
    #[cfg_attr(feature = "contract", schemars(description = "Words in Markdown."))]
    Md,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "An image, in bytes.", extend("x-tisty-since" = "1.1"))
    )]
    Gif,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "An image, in bytes.", extend("x-tisty-since" = "1.1"))
    )]
    Webp,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Data, well formed.", extend("x-tisty-since" = "1.1"))
    )]
    Json,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "A calendar.", extend("x-tisty-since" = "1.1"))
    )]
    Ics,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "An outline, as the readers of feeds share.", extend("x-tisty-since" = "1.1"))
    )]
    Opml,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "A page. One that runs anything or brings anything from outside is refused: its images and fonts go inside it. A link the person follows stays, and a form sends nothing.", extend("x-tisty-since" = "1.1"))
    )]
    Html,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Several files, in bytes. Tisty looks into each one, and refuses it whole for one that could run or that it does not know, an svg or another zip among them. A page in it is as one alone: each carries its own style and images inside it, and shows no other file of the zip.", extend("x-tisty-since" = "1.1"))
    )]
    Zip,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "A workbook, which Tisty writes from a table.", extend("x-tisty-since" = "1.1"))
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
            Self::Gif => "gif",
            Self::Webp => "webp",
            Self::Json => "json",
            Self::Ics => "ics",
            Self::Opml => "opml",
            Self::Html => "html",
            Self::Zip => "zip",
            Self::Xlsx => "xlsx",
        }
    }
}
