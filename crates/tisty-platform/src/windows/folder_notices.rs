use std::path::{Component, Path, Prefix};

use super::{System, system32};
use crate::FolderNotices;

impl FolderNotices for System {
    const HOLDS_THOSE_ABOVE: bool = true;

    // A folder heard is held open, which keeps its disk from being ejected, and Windows calls a USB disk a fixed one.
    fn gives_notice(&self, at: &Path) -> bool {
        let own = system32().ok().and_then(|at| letter(&at));
        letter(at).is_some_and(|on| own.is_some_and(|own| own.eq_ignore_ascii_case(&on)))
    }
}

// A share and a folder of WSL have none: their real path is always a network one.
fn letter(at: &Path) -> Option<u8> {
    match at.components().next()? {
        Component::Prefix(prefix) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => Some(letter),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
#[path = "folder_notices_test.rs"]
mod tests;
