use crate::family::{Family, delicate};
use crate::permission::Class;

/// Lets the person be asked, where something read holds a password. By itself it uncovers none.
pub const PASS: &str = "secrets.pass";
/// Judged at each thing a plugin that talks to agents would send out. No call of its own opens it.
pub const CONFIRMED: &str = "sends.confirmed";

pub const FAMILY: Family = Family {
    permissions: &[
        delicate(PASS, Class::Critical).ready(),
        delicate(CONFIRMED, Class::Critical).ready(),
    ],
    doors: &[],
};
