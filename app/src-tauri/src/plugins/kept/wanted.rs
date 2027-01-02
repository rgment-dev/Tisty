use std::path::Path;

use tisty_plugin::approved;
use tisty_plugin::health::{HEALTH, Marks};
use tisty_plugin::record::Installed;

use super::approved::{record, records};

pub(crate) fn marks(cache: &Path) -> Marks {
    std::fs::read(cache.join(HEALTH))
        .map(|bytes| Marks::read(&bytes))
        .unwrap_or_default()
}

// Shut by a failure, by a safe start or by an answer it waits for, it is still one the person wants. Turned off, removed or
// withdrawn by the directory it is not.
pub(crate) fn still_wanted(
    cache: &Path,
    marks: &Marks,
    community: bool,
    record: &Installed,
) -> bool {
    (community || record.is_official())
        && !approved::is_turned_off(cache, &record.id)
        && marks.withdrawn(record).is_none()
}

/// What the person approves of a plugin they want on, whether it is open, opening or shut.
pub(crate) fn wanted(cache: &Path, community: bool, id: &str) -> Option<Installed> {
    let marks = marks(cache);
    record(cache, id).filter(|record| still_wanted(cache, &marks, community, record))
}

/// Every plugin the person wants on, as they approved it.
pub(crate) fn all_wanted(cache: &Path, community: bool) -> Vec<Installed> {
    let marks = marks(cache);
    let mut all = records(cache);
    all.retain(|record| still_wanted(cache, &marks, community, record));
    all
}
