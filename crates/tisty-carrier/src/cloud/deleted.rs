use std::collections::BTreeSet;
use std::path::Path;

use super::histories::{From, Side, not_held, segment_of};
use super::mirror::PAPERS;
use crate::{Hitch, Seen};

/// What this computer knows of the documents deleted for good. A plain copy with no sealed twin is either one of those
/// or one nobody sealed, and only the history tells them apart.
pub struct Deleted<'a> {
    pub data: &'a Path,
    /// The documents the history says were deleted and nothing names any more, or none while it cannot be trusted.
    /// Asked only once the history here is known to hold the sealed one, so what it answers is no older than that.
    pub said: &'a dyn Fn() -> Option<BTreeSet<String>>,
}

impl Deleted<'_> {
    pub(super) fn papers(&self, sealed: &Side) -> Result<BTreeSet<String>, Hitch> {
        if !heard_all(self.data, sealed)? {
            return Ok(BTreeSet::new());
        }
        let root = self.data.join(PAPERS);
        let gone = |id: &String| {
            let at = tisty_core::docs::resolve(&root, id).ok()?;
            let absent = at
                .symlink_metadata()
                .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
            let named = format!("{PAPERS}/{}", at.file_name()?.to_str()?);
            absent.then_some(named)
        };
        let said = (self.said)().unwrap_or_default();
        Ok(said.iter().filter_map(gone).collect())
    }
}

// A computer that just joined, or that has a round to go, has not heard of what another one brought back.
pub(super) fn heard_all(data: &Path, sealed: &Side) -> Result<bool, Hitch> {
    Ok(unheard(data, sealed)?.is_none())
}

/// The computers whose history there is not whole here, or none once it was all heard. Nobody is named where none is there.
pub(super) fn unheard(data: &Path, sealed: &Side) -> Result<Option<BTreeSet<String>>, Hitch> {
    let here = Side {
        listed: &histories(data).unwrap_or_default(),
        from: From::Here(data),
    };
    let said_there = sealed
        .listed
        .iter()
        .any(|one| segment_of(&one.name).is_some());
    let late = not_held(sealed, &here)?;
    Ok((!said_there || !late.is_empty()).then_some(late))
}

fn histories(data: &Path) -> std::io::Result<Vec<Seen>> {
    let mut found = Vec::new();
    for device in std::fs::read_dir(data.join(tisty_sync::STORE))? {
        let device = device?;
        if !device.file_type()?.is_dir() {
            continue;
        }
        for one in std::fs::read_dir(device.path())? {
            let one = one?;
            let (device, leaf) = (device.file_name(), one.file_name());
            let (Some(device), Some(leaf)) = (device.to_str(), leaf.to_str()) else {
                continue;
            };
            let name = format!("{}/{device}/{leaf}", tisty_sync::STORE);
            if segment_of(&name).is_some() {
                found.push(Seen {
                    name,
                    bytes: one.metadata()?.len(),
                    hash: String::new(),
                    revision: String::new(),
                });
            }
        }
    }
    Ok(found)
}
