use serde::Deserialize;

use super::{Call, Maybe};
use crate::family::{Family, hears};

pub const PERMISSION: &str = "ui.views";
pub const TOLD_WITHIN_MS: u64 = 2_000;

pub const FAMILY: Family = Family {
    permissions: &[],
    doors: &[hears("view.changed", &[PERMISSION]).ready()],
};

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ViewChanged {
    /// The task or the document the person has open now, named as links.getCard takes it. It is left out when nothing is open and when the plugin may not read what is, and it does not say which.
    #[serde(default)]
    pub near: Maybe<String>,
}

impl Call for ViewChanged {
    const NAME: &'static str = "view.changed";
    type Value = ();
}

#[cfg(feature = "contract")]
pub(super) mod told;
