use std::path::Path;

use tisty_core::api::documents::entries;
use tisty_core::model::Kept;
use tisty_core::witness::{self, Fact, channel};

use super::Session;

// Only of a document whose entries somebody asked for: any other pays one look for a file that is not there.
pub(super) fn moved(data: &Path, kept: &Kept, body: &str) -> Option<entries::Reading> {
    let seen = entries::seen(data, &kept.file).filter(|one| !one.is_of(body))?;
    let log = &kept.entries_led;
    Some(entries::telling(body, seen.by(), log, Some(&seen)))
}

impl Session {
    // One not kept is only read again: the ids are told apart from the older one the next time.
    pub(super) fn entries_seen(&self, file: &str, read: Option<entries::Reading>) {
        let seen = read.and_then(|one| one.seen);
        if let Some(Err(e)) = seen.map(|seen| entries::keep(self.paths.data(), file, &seen)) {
            witness::warn(
                channel::WINDOW,
                "the entries of a document could not be kept as last seen",
                &[
                    ("file", Fact::Id(file.to_string())),
                    ("why", Fact::Why(e.to_string())),
                ],
            );
        }
    }
}
