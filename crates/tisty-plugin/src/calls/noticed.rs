use serde::Deserialize;

use super::Call;
use crate::family::{Family, hears, permission};
use crate::permission::Class;

pub const HEARD_WITHIN_MS: u64 = 10_000;
/// Each one listened to takes a thread and, where the system says nothing, a look at all of it every so often.
pub const MOST_HEARD: usize = 20;

pub const HEAR: &str = "files.hear";

pub const FAMILY: Family = Family {
    permissions: &[permission(HEAR, Class::Minimal).ready()],
    doors: &[hears("places.changed", &[HEAR]).ready()],
};

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PlacesChanged {
    /// Which place, as places.list names it.
    pub place: String,
}

impl Call for PlacesChanged {
    const NAME: &'static str = "places.changed";
    type Value = ();
}

#[cfg(feature = "contract")]
pub(super) mod told;
