use serde::{Deserialize, Serialize};

use super::things::Settled;
use super::{Call, Count, Few, Listed, Maybe, Text};
use crate::family::{Family, asks, delicate, narrowed, reads};
use crate::permission::{Class, Narrowing};
use crate::programs_here::{LONGEST, MOST, PROGRAMS};

pub const LONGEST_SECONDS: usize = 3_600;

const RECORD: &str = "device.record";

pub const FAMILY: Family = Family {
    permissions: &[
        narrowed(PROGRAMS, Class::Medium, Narrowing::RequiredPrograms).ready(),
        delicate(RECORD, Class::Risky).ready(),
    ],
    doors: &[
        reads("device.findPrograms", &[PROGRAMS]).outside().ready(),
        asks("device.record", &[RECORD]).ready(),
    ],
};

/// What to record.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Recorded {
    /// Sound, from the microphone.
    Sound,
    /// One photo, from the camera.
    Photo,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DeviceRecord {
    /// What to record.
    pub kind: Recorded,
    /// The most seconds of sound. Left out, until the person stops it, up to an hour.
    #[serde(default)]
    pub seconds: Maybe<Count<LONGEST_SECONDS>>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DeviceFindPrograms {
    /// The bare names of the programs, each among those its permission names in the manifest.
    pub names: Few<Text<LONGEST>, MOST>,
}

/// A program the plugin asked about.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct DeviceProgram {
    /// Its name, as the plugin said it.
    pub name: String,
    /// Whether it is on this computer.
    pub found: bool,
}

impl Call for DeviceFindPrograms {
    const NAME: &'static str = "device.findPrograms";
    type Value = Listed<DeviceProgram>;
}

impl Call for DeviceRecord {
    const NAME: &'static str = "device.record";
    type Value = Settled;
}

#[cfg(feature = "contract")]
pub(super) mod told;
