use std::collections::BTreeSet;
use std::path::Path;

use super::histories::segment_of;
use super::mirror::PAPERS;
use crate::Seen;

/// What this computer knows of the documents deleted for good. A plain copy with no sealed twin is either one of those
/// or one nobody sealed, and only the history tells them apart.
pub struct Deleted<'a> {
    pub data: &'a Path,
    /// The documents the history says were deleted and nothing names any more, or none while it cannot be trusted.
    /// Asked only once the history here is known to hold the sealed one, so what it answers is no older than that.
    pub said: &'a dyn Fn() -> Option<BTreeSet<String>>,
}

impl Deleted<'_> {
    pub(super) fn papers(&self, sealed: &[Seen]) -> BTreeSet<String> {
        if !self.heard_all(sealed) {
            return BTreeSet::new();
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
        (self.said)()
            .unwrap_or_default()
            .iter()
            .filter_map(gone)
            .collect()
    }

    // A computer that just joined, or that has a round to go, has not heard of what another one brought back.
    fn heard_all(&self, sealed: &[Seen]) -> bool {
        let mut segments = sealed
            .iter()
            .filter(|one| segment_of(&one.name).is_some())
            .peekable();
        segments.peek().is_some()
            && segments.all(|one| {
                std::fs::metadata(self.data.join(&one.name))
                    .is_ok_and(|here| here.len() >= one.bytes)
            })
    }
}
