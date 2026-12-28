use std::path::Path;

use super::{ends_whole, read_all};
use crate::Error;
use crate::cache::fingerprint;
use crate::witness::{self, Fact, channel};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum History {
    Whole,
    /// A line in it no longer reads, though its file may keep the length the cache knows it by.
    Damaged,
    /// Something was on its way or could not be reached, so nothing is known yet.
    Unsure,
}

/// Read twice with `pause` in between, so nothing that was only on its way is taken for damage. A file cut
/// at its end is left to whoever opens the store, who sets that line aside and tells the person.
pub fn looked_over(store_root: &Path, pause: impl FnOnce()) -> History {
    let before = fingerprint(store_root);
    let first = read(store_root);
    if first != History::Damaged {
        return first;
    }
    pause();
    match read(store_root) {
        History::Damaged if fingerprint(store_root) != before => History::Unsure,
        again => again,
    }
}

fn read(store_root: &Path) -> History {
    let why = match read_all(store_root) {
        Ok(_) => return History::Whole,
        Err(why) => why,
    };
    if !matches!(&why, Error::MalformedEvent { file, .. } if ends_whole(Path::new(file))) {
        return History::Unsure;
    }
    witness::error(
        channel::STORE,
        "a line of the history no longer reads",
        &[("why", Fact::Why(why.to_string()))],
    );
    History::Damaged
}

#[cfg(test)]
#[path = "damaged_test.rs"]
mod tests;
