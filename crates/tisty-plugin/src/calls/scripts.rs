use serde::{Deserialize, Serialize};

use super::things::{FileName, LONGEST_PLACE, Outcome};
use super::{Call, Maybe, Text};
use crate::family::{Family, asks, permission};
use crate::permission::Class;

const KEEP: &str = "processes.keep";

pub const FAMILY: Family = Family {
    permissions: &[permission(KEEP, Class::Critical)],
    doors: &[asks("processes.keep", &[KEEP])],
};

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ProcessesKeep {
    /// The name of the script. It ends in .ps1, .sh, .py or .js, and that says what runs it.
    pub name: FileName,
    /// The script, whole, up to 64 KB of UTF-8. The person reads all of it before they say yes.
    pub script: String,
    /// Where it runs, a place as places.list names it. Left out, an empty folder of Tisty's.
    #[serde(default)]
    pub place: Maybe<Text<LONGEST_PLACE>>,
}

/// A script the person approved.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ScriptKept {
    /// How it ended.
    pub answer: Outcome,
    /// The line another program runs it with, the same for good, or null when they said no.
    pub line: Option<String>,
}

impl Call for ProcessesKeep {
    const NAME: &'static str = "processes.keep";
    type Value = ScriptKept;
}

#[cfg(feature = "contract")]
pub(super) mod told;
