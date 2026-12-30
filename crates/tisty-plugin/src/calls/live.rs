use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{Call, Maybe, Text};
use crate::family::{Family, hears, reads};

pub const LONGEST_METHOD: usize = 64;
pub const LONGEST_WATCH: usize = 64;
pub const TOLD_WITHIN_MS: u64 = 10_000;
pub const READ_WITHIN_MS: u64 = 30_000;

pub const FAMILY: Family = Family {
    permissions: &[],
    doors: &[
        reads("live.watch", &[]).ready(),
        hears("live.changed", &[]).ready(),
        reads("live.drop", &[]).ready(),
    ],
};

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LiveWatch {
    /// The name of a call that reads what Tisty holds, as tasks.list.
    pub method: Text<LONGEST_METHOD>,
    /// What to send it, as when calling it. No after: it always comes whole.
    #[serde(default)]
    pub args: Maybe<Map<String, Value>>,
}

/// What the plugin watches from now on.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct Watching {
    /// Its name, which live.changed says each time.
    pub watch: String,
}

/// What comes with a change.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum LiveKind {
    /// The whole answer, in place of the one before.
    Whole,
    /// Only what came after the one before, of what only grows.
    More,
    /// Nothing more: it can no longer be read. The plugin need not drop it.
    Over,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LiveChanged {
    /// Which one, as live.watch named it.
    pub watch: String,
    /// What comes with it.
    pub kind: LiveKind,
    /// What the call answers now, with every page of it. Null when it is over.
    pub value: Value,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LiveDrop {
    /// Which one, as live.watch named it.
    pub watch: Text<LONGEST_WATCH>,
}

impl Call for LiveWatch {
    const NAME: &'static str = "live.watch";
    type Value = Watching;
}

impl Call for LiveChanged {
    const NAME: &'static str = "live.changed";
    type Value = ();
}

impl Call for LiveDrop {
    const NAME: &'static str = "live.drop";
    type Value = ();
}

#[cfg(feature = "contract")]
pub(super) mod told;
