use std::path::{Path, PathBuf};

use super::System;
use crate::FolderNotices;

// What another computer, or Windows from outside WSL, writes there never reaches this kernel.
const FAR: [&str; 14] = [
    "9p",
    "afs",
    "ceph",
    "cifs",
    "davfs",
    "drvfs",
    "glusterfs",
    "ncpfs",
    "nfs",
    "nfs4",
    "smb3",
    "smbfs",
    "vboxsf",
    "virtiofs",
];

impl FolderNotices for System {
    const HOLDS_THOSE_ABOVE: bool = false;

    fn gives_notice(&self, at: &Path) -> bool {
        std::fs::read_to_string("/proc/self/mountinfo").is_ok_and(|told| near(&told, at))
    }
}

fn near(mounts: &str, at: &Path) -> bool {
    mounts
        .lines()
        .filter_map(mounted)
        .filter(|(on, _)| at.starts_with(on))
        // The last one mounted on the same folder is the one seen.
        .max_by_key(|(on, _)| on.components().count())
        .is_some_and(|(_, kind)| !kind.starts_with("fuse") && !FAR.contains(&kind))
}

fn mounted(line: &str) -> Option<(PathBuf, &str)> {
    let (place, kind) = line.split_once(" - ")?;
    Some((
        PathBuf::from(unescaped(place.split(' ').nth(4)?)),
        kind.split(' ').next()?,
    ))
}

fn unescaped(said: &str) -> String {
    said.replace(r"\040", " ")
        .replace(r"\011", "\t")
        .replace(r"\012", "\n")
        .replace(r"\134", r"\")
}

#[cfg(test)]
#[path = "folder_notices_test.rs"]
mod tests;
