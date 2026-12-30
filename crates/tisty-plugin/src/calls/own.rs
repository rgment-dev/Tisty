use std::collections::BTreeMap;

use serde::de::{Deserializer, Error};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[cfg(tisty_flag = "plugin_api_next")]
use super::Maybe;
#[cfg(tisty_flag = "plugin_api_next")]
use super::things::Thing;
use super::{Call, Listed};
use crate::own::key_ok;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Key(pub String);

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let said = String::deserialize(from)?;
        match key_ok(&said) {
            true => Ok(Self(said)),
            false => Err(D::Error::custom("key")),
        }
    }
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct StoreGet {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The name it was kept under.")
    )]
    pub key: Key,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            extend("x-tisty-since" = "1.1"),description = "What it hangs from. Left out, what hangs from nothing.")
    )]
    pub of: Maybe<Thing>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct StoreSet {
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "A name the plugin chooses, with no control characters. It is never a path."
        )
    )]
    pub key: Key,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Any JSON, up to 64 KB once written.")
    )]
    pub value: Value,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            extend("x-tisty-since" = "1.1"),
            description = "What it hangs from: a task, a document, an entry or a folder the plugin may read. It leaves with it for good."
        )
    )]
    pub of: Maybe<Thing>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            extend("x-tisty-since" = "1.1"),
            description = "Whether it goes to the person's other computers: true needs store.synced, false keeps it on this one alone and takes it from the others. Left out, it stays where it was, and something new stays on this computer, or goes to the others when the plugin has only store.synced."
        )
    )]
    pub sync: Maybe<bool>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct StoreDelete {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The name it was kept under.")
    )]
    pub key: Key,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            extend("x-tisty-since" = "1.1"),description = "What it hangs from. Left out, what hangs from nothing.")
    )]
    pub of: Maybe<Thing>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct StoreList {
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            extend("x-tisty-since" = "1.1"),
            description = "Only the names kept under this. Left out, those that hang from nothing."
        )
    )]
    pub of: Maybe<Thing>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            extend("x-tisty-since" = "1.1"),
            description = "True for those that go to the person's other computers, false for those that stay on this one. Left out, both."
        )
    )]
    pub synced: Maybe<bool>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SettingsGet {}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "What the plugin kept under a name.")
)]
pub struct Stored {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "What was kept, or null when there is nothing.")
    )]
    pub value: Value,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "Whether a name was let go.")
)]
pub struct Deleted {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "False when there was nothing under that name.")
    )]
    pub deleted: bool,
}

impl Call for StoreGet {
    const NAME: &'static str = "store.get";
    type Value = Stored;
}

impl Call for StoreSet {
    const NAME: &'static str = "store.set";
    type Value = ();
}

impl Call for StoreDelete {
    const NAME: &'static str = "store.delete";
    type Value = Deleted;
}

impl Call for StoreList {
    const NAME: &'static str = "store.list";
    type Value = Listed<Key>;
}

impl Call for SettingsGet {
    const NAME: &'static str = "settings.get";
    type Value = BTreeMap<String, Value>;
}

#[cfg(feature = "contract")]
mod told;
