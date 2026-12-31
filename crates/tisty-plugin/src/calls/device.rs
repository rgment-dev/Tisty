use serde::Deserialize;

use super::things::Settled;
use super::{Call, Count, Maybe};
use crate::family::{Family, asks, delicate};
use crate::permission::Class;

pub const LONGEST_SECONDS: usize = 3_600;

const RECORD: &str = "device.record";

pub const FAMILY: Family = Family {
    permissions: &[delicate(RECORD, Class::Risky).ready()],
    doors: &[asks("device.record", &[RECORD]).ready()],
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

impl Call for DeviceRecord {
    const NAME: &'static str = "device.record";
    type Value = Settled;
}

#[cfg(feature = "contract")]
pub(super) mod told;
