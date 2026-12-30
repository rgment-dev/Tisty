use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::own::Key;
use super::things::Thing;
use super::{Call, Listed, Maybe, Text};
use crate::family::{Family, permission, reads};
use crate::own::PERMISSION;
use crate::permission::Class;

/// What keeps something on the person's other computers too. With it alone, only what travels is there for the plugin.
pub const SYNCED: &str = "store.synced";
pub const LONGEST_AFTER: usize = 600;
pub const MOST_AT_ONCE: usize = 500;

pub const FAMILY: Family = Family {
    permissions: &[permission(SYNCED, Class::Minimal).ready()],
    doors: &[reads("store.getAll", &[PERMISSION, SYNCED]).ready()],
};

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct StoreGetAll {
    /// Only what is kept under this name, whatever it hangs from. Left out, all.
    #[serde(default)]
    pub key: Maybe<Key>,
    /// The next of the page before. Left out, from the start.
    #[serde(default)]
    pub after: Maybe<Text<LONGEST_AFTER>>,
}

/// Something the plugin keeps, with its name and its place.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct StoreCard {
    /// The name it is kept under.
    pub key: String,
    /// What it hangs from, or null when it hangs from nothing.
    pub of: Option<Thing>,
    /// What was kept.
    pub value: Value,
    /// Whether it goes to the person's other computers.
    pub synced: bool,
}

impl Call for StoreGetAll {
    const NAME: &'static str = "store.getAll";
    type Value = Listed<StoreCard>;
}

#[cfg(feature = "contract")]
pub(super) mod told;
