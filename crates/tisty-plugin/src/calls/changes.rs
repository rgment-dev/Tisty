#[cfg(feature = "contract")]
use serde::Deserialize;
use serde::Serialize;

pub const MOST_CHANGES: usize = 200;

#[cfg(all(feature = "contract", not(tisty_flag = "plugin_api_next")))]
mod said {
    pub const WHAT_BECAME: &str = "What became of a task, by how it stood and how it stands.";
    pub const ONE_CHANGED: &str = "One task that changed.";
    pub const WHICH_CHANGED: &str = "The id of the task.";
}
#[cfg(all(feature = "contract", tisty_flag = "plugin_api_next"))]
mod said {
    pub const WHAT_BECAME: &str =
        "What became of a task or a document, by how it stood and how it stands.";
    pub const ONE_CHANGED: &str = "One task or one document that changed.";
    pub const WHICH_CHANGED: &str = "The id of the task or the document.";
}
#[cfg(feature = "contract")]
use said::{ONE_CHANGED, WHAT_BECAME, WHICH_CHANGED};

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(Deserialize, schemars::JsonSchema),
    schemars(description = WHAT_BECAME)
)]
#[serde(rename_all = "kebab-case")]
pub enum Became {
    #[cfg_attr(
        all(feature = "contract", not(tisty_flag = "plugin_api_next")),
        schemars(description = "A task the plugin may read is there now.")
    )]
    #[cfg_attr(
        all(feature = "contract", tisty_flag = "plugin_api_next"),
        schemars(description = "A task or a document the plugin may read is there now.")
    )]
    Created,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Something of it changed: read it again.")
    )]
    Changed,
    #[cfg_attr(feature = "contract", schemars(description = "It was closed as done."))]
    Closed,
    #[cfg_attr(feature = "contract", schemars(description = "It is open again."))]
    Reopened,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "It was deleted, hidden or dropped, or left what the plugin may read; never which."
        )
    )]
    Removed,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(Deserialize, schemars::JsonSchema),
    schemars(description = ONE_CHANGED)
)]
pub struct TaskChange {
    #[cfg_attr(feature = "contract", schemars(description = WHICH_CHANGED))]
    pub id: String,
    #[cfg_attr(feature = "contract", schemars(description = "What became of it."))]
    pub change: Became,
}
