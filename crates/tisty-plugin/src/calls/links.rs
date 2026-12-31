use serde::Deserialize;

use super::{Call, Maybe, Text};
#[cfg(tisty_flag = "plugin_api_next")]
use super::{Few, tasks::TaskFilter, things::Filter};

pub mod cards;

pub use cards::{FileFacts, LinkCard, Network, Preview};
#[cfg(tisty_flag = "plugin_api_next")]
pub use cards::{NodeKind, Relation, RelationName, RelationWay};

pub const LONGEST_NODE_ID: usize = 1_000;
#[cfg(tisty_flag = "plugin_api_next")]
pub const MOST_NODE_KINDS: usize = 5;

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LinksGetNetwork {
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The id of the node to start beside. Left out, it is what was touched last."
        )
    )]
    pub near: Maybe<Text<LONGEST_NODE_ID>>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Only the nodes that meet it, with the links between them.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    #[cfg(tisty_flag = "plugin_api_next")]
    pub every: Maybe<Box<NodeFilter>>,
}

/// Which nodes of the links. What it leaves out is not told, nor counted.
#[cfg(tisty_flag = "plugin_api_next")]
#[derive(Debug, Default, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct NodeFilter {
    /// Any of these kinds. Left out or empty, all of them. A tag or a file comes only beside a task or a document that comes.
    #[serde(default)]
    pub kinds: Maybe<Few<NodeKind, MOST_NODE_KINDS>>,
    /// Of the documents, only those that meet it. One whose header cannot be read now is left out.
    #[serde(default)]
    pub docs: Maybe<Box<Filter>>,
    /// Of the tasks, only those that meet it.
    #[serde(default)]
    pub tasks: Maybe<Box<TaskFilter>>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LinksGetCard {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of a task or a document, as the network gives it.")
    )]
    pub id: Text<LONGEST_NODE_ID>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LinksGetFile {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the file, as the network gives it.")
    )]
    pub id: Text<LONGEST_NODE_ID>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LinksGetPreview {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the file, as the network gives it.")
    )]
    pub id: Text<LONGEST_NODE_ID>,
}

impl Call for LinksGetNetwork {
    const NAME: &'static str = "links.getNetwork";
    type Value = Option<Network>;
}

impl Call for LinksGetCard {
    const NAME: &'static str = "links.getCard";
    type Value = Option<LinkCard>;
}

impl Call for LinksGetFile {
    const NAME: &'static str = "links.getFile";
    type Value = FileFacts;
}

impl Call for LinksGetPreview {
    const NAME: &'static str = "links.getPreview";
    type Value = Option<Preview>;
}

#[cfg(feature = "contract")]
mod told;
