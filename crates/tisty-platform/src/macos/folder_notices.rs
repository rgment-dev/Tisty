use std::path::Path;

use super::System;
use crate::FolderNotices;

impl FolderNotices for System {
    // Shared folders and outside disks are mounted there, and a watched disk may refuse to be ejected.
    fn gives_notice(&self, at: &Path) -> bool {
        !at.starts_with("/Volumes") && !at.starts_with("/Network")
    }
}

#[cfg(test)]
#[path = "folder_notices_test.rs"]
mod tests;
