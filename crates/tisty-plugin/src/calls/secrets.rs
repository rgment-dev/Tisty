use crate::family::{Family, delicate};
use crate::permission::Class;

/// Judged where words cross into Tisty, out of it or to an agent. No call of its own opens it.
pub const PASS: &str = "secrets.pass";
/// Judged at each thing a plugin that talks to agents would send out. No call of its own opens it.
pub const CONFIRMED: &str = "sends.confirmed";

pub const FAMILY: Family = Family {
    permissions: &[
        delicate(PASS, Class::Critical),
        delicate(CONFIRMED, Class::Critical).ready(),
    ],
    doors: &[],
};
