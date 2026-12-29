use crate::family::{Family, permission};
use crate::permission::Class;

/// What store.set needs besides for what it keeps to travel. No call of its own opens it.
pub const SYNCED: &str = "store.synced";

pub const FAMILY: Family = Family {
    permissions: &[permission(SYNCED, Class::Minimal)],
    doors: &[],
};
