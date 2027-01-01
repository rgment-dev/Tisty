//! What a plugin may write in the person's tasks, from the calls of the tasks and from an entry that becomes one.

mod asked;
mod entry;
mod written;

pub(crate) use asked::*;
pub(crate) use entry::{from_an_entry, writes};
pub(crate) use written::*;

pub(crate) const PERMISSION: &str = "tasks.write";
