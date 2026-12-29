use std::fs::OpenOptions;
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use same_file::Handle;

use super::System;
use crate::Workplaces;
use crate::contracts::workplaces::Kept;

const ITS_OWN_ENTRY: u32 = 0x0220_0000;
const READ_AND_WRITTEN: u32 = 0x3;
const NOT_FROM_HERE: &str = "NoDefaultCurrentDirectoryInExePath";

impl Workplaces for System {
    // Open and not shared for deleting, neither it nor any folder above it can be renamed or taken away.
    fn working_in(&self, mut command: Command, real: &Path) -> io::Result<(Command, Kept)> {
        let kept = OpenOptions::new()
            .read(true)
            .share_mode(READ_AND_WRITTEN)
            .custom_flags(ITS_OWN_ENTRY)
            .open(real)?;
        let stands = std::fs::canonicalize(real)? == real
            && Handle::from_file(kept.try_clone()?)? == Handle::from_path(real)?;
        if !stands || !kept.metadata()?.is_dir() {
            return Err(io::ErrorKind::NotADirectory.into());
        }
        command.current_dir(plain(real)).env(NOT_FROM_HERE, "1");
        Ok((command, Box::new(kept)))
    }
}

// Many programs do not take a folder written the way the system canonicalizes it.
fn plain(real: &Path) -> PathBuf {
    let said = real.to_string_lossy();
    match (said.strip_prefix(r"\\?\UNC\"), said.strip_prefix(r"\\?\")) {
        (Some(share), _) => PathBuf::from(format!(r"\\{share}")),
        (None, Some(rest)) => PathBuf::from(rest),
        (None, None) => real.to_path_buf(),
    }
}

#[cfg(test)]
#[path = "workplaces_test.rs"]
mod tests;
