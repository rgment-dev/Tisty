//! Syncing and changes from outside: histories, rounds, vouched keys, parcels, backups, linked files, the AGENTS folder and
//! what plugins keep for every computer.

pub use crate::{
    agents, answering, backup, counting, crossing, holes, lately, left_behind, linked, moved,
    moving, parcel, parting, person, plugin_data, signed_parcel, turned, vouched,
};

pub mod stirring {
    pub use crate::stirring::{rung, stir};
}

pub mod unvouched {
    pub use crate::unvouched::{Unvouched, Vouch, unvouched, vouch};
}
