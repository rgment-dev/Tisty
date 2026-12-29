use serde::{Deserialize, Serialize};

use super::things::Opened;
use super::{Call, Change, Count, Day, Listed, Maybe, Text};
use crate::family::{Family, hears, permission, reads, writes};
use crate::permission::Class;

pub const LONGEST_ALARM: usize = 64;
pub const MOST_UNITS: usize = 1_000;
pub const RUNG_WITHIN_MS: u64 = 10_000;
pub const MOST_ALARMS: usize = 20;
pub const MOST_RINGS_A_DAY: u16 = 100;
pub const LEAST_MINUTES_APART: i64 = 15;

pub const OWN: &str = "clock.own";

pub const FAMILY: Family = Family {
    permissions: &[permission(OWN, Class::Minimal).ready()],
    doors: &[
        writes("clock.set", &[OWN]).ready(),
        reads("clock.list", &[OWN]).ready(),
        hears("clock.rang", &[OWN]).ready(),
    ],
};

/// A length of time.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ClockUnit {
    /// A minute.
    Minute,
    /// An hour.
    Hour,
    /// A day, whatever the clocks do that night.
    Day,
    /// A week.
    Week,
    /// A month. One with no such day takes its last.
    Month,
}

/// How often to wake.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ClockEvery {
    /// How many of them go by each time.
    pub count: Count<MOST_UNITS>,
    /// Of what.
    pub unit: ClockUnit,
}

/// When to wake.
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ClockWhen {
    /// When, in the person's own time, as 2026-12-21T09:30. A day alone is its first minute.
    pub at: Day,
    /// How often from then on. Left out, once.
    #[serde(default)]
    pub every: Maybe<ClockEvery>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ClockSet {
    /// What the plugin calls it, as the person reads it in Settings. Asked for again, it takes the place of the one before.
    pub alarm: Text<LONGEST_ALARM>,
    /// When to wake, or null to stop.
    // Said with a function, one left out is refused; without it, serde would take it for null and stop the alarm.
    #[serde(deserialize_with = "Change::deserialize")]
    pub when: Change<ClockWhen>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ClockList {}

/// An alarm of the plugin.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ClockAlarm {
    /// Which one, as clock.set named it.
    pub alarm: String,
    /// How often it wakes the plugin, or null for once.
    pub every: Option<ClockEvery>,
    /// When it wakes it next, in the person's own time, as 2026-12-21T09:30. Null while it is off.
    pub next: Option<String>,
    /// Whether the person turned it off in Settings. Only they turn it on again.
    pub off: bool,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ClockRang {
    /// Which one, as clock.set named it.
    pub alarm: String,
    /// When it was for, in the person's own time.
    pub at: String,
    /// Whether it comes over a minute after its time: Tisty was closed, or the computer slept. However many passed, it comes once.
    pub late: bool,
}

impl Call for ClockSet {
    const NAME: &'static str = "clock.set";
    type Value = Opened;
}

impl Call for ClockList {
    const NAME: &'static str = "clock.list";
    type Value = Listed<ClockAlarm>;
}

impl Call for ClockRang {
    const NAME: &'static str = "clock.rang";
    type Value = ();
}

#[cfg(feature = "contract")]
pub(super) mod told;
