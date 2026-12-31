use std::fs::Metadata;
use std::hash::Hash;
use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Whether two paths are one file. It compares no content and sees no change.
pub trait FileIdentity {
    type Twin: Eq + Hash;
    /// `volume:index` in hexadecimal, kept in front of a path and read back, so its form never changes.
    fn told_apart(&self, at: &Path) -> Option<String>;
    fn twin(&self, told: &Metadata, at: &Path) -> io::Result<Self::Twin>;

    fn folder_mark(&self, at: &Path) -> Option<FolderMark> {
        let made = std::fs::metadata(at).and_then(|told| told.created());
        Some(FolderMark {
            mark: self.told_apart(at)?,
            born: made.ok().and_then(nanos),
        })
    }
}

/// What a folder is known by once time went by, when its disk may go by another number.
#[derive(Debug, Clone)]
pub struct FolderMark {
    /// As `told_apart` gives it.
    pub mark: String,
    /// When it was made, in nanoseconds since 1970; `None` when its disk does not say.
    pub born: Option<u64>,
}

impl FolderMark {
    pub fn volume(&self) -> &str {
        self.mark.split(':').next().unwrap_or_default()
    }

    fn index(&self) -> &str {
        self.mark.split(':').next_back().unwrap_or_default()
    }

    /// An index is given again once its folder is gone, so with no date the number of the disk has to be the same too.
    pub fn is(&self, other: &Self) -> bool {
        match (self.born, other.born) {
            (Some(was), Some(now)) => was == now && self.index() == other.index(),
            _ => self.mark == other.mark,
        }
    }
}

/// The third day of 1980: the first one is what a FAT disk says of its root, in local time.
const FIRST_DATE: Duration = Duration::from_secs(3_654 * 86_400);

// A disk that keeps no date says 1601, 1970 or 1980, the same as any other such disk.
fn nanos(made: SystemTime) -> Option<u64> {
    let since = made.duration_since(UNIX_EPOCH).ok()?;
    let since = Some(since).filter(|since| *since >= FIRST_DATE)?;
    u64::try_from(since.as_nanos()).ok()
}

/// The one form `told_apart` writes, or nothing when the system gives no index.
pub(crate) fn mark(volume: u64, index: u64) -> Option<String> {
    (index != 0).then(|| format!("{volume:x}:{index:x}"))
}

#[cfg(test)]
#[path = "file_identity_test.rs"]
mod tests;
