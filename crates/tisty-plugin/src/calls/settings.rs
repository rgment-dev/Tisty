use serde::{Deserialize, Serialize};

use super::Call;
use crate::family::{Family, permission, reads};
use crate::permission::Class;

const STATE: &str = "settings.state";

pub const FAMILY: Family = Family {
    permissions: &[permission(STATE, Class::Medium).ready()],
    doors: &[reads("settings.check", &[STATE]).outside().ready()],
};

/// A page of the settings of Tisty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum SettingsSection {
    /// What Tisty writes for the agents of this computer, and in whose folders.
    Agents,
    /// How Tisty looks, and its language. Since 1.1.
    Window,
    /// When and how Tisty tells the person of something. Since 1.1.
    Notices,
    /// How documents are written and signed. Since 1.1.
    Writing,
    /// What Tisty keeps on this computer, and how much it weighs. Since 1.1.
    Storage,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SettingsCheck {
    /// Which page of the settings of Tisty, as ui.open names it.
    pub section: SettingsSection,
}

/// How what a page of the settings of Tisty turns on stands.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum SectionState {
    /// Something of it is on.
    On,
    /// It waits for the person there.
    Asks,
    /// None of it is on.
    Off,
}

/// How a page of the settings of Tisty stands.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct SectionChecked {
    /// Its state, or null for a page with nothing to turn on or off.
    pub state: Option<SectionState>,
}

impl Call for SettingsCheck {
    const NAME: &'static str = "settings.check";
    type Value = SectionChecked;
}

#[cfg(feature = "contract")]
pub(super) mod told;
