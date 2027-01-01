use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

// The folders of the runs going on now; any other there is one a run left when Tisty ended under it.
static LIVE: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// What a run could not take away with it, because Tisty ended while it ran: no run of this Tisty uses it.
pub fn swept(scratch: &Path) {
    let live = live();
    for one in std::fs::read_dir(scratch).into_iter().flatten().flatten() {
        if !live.contains(&one.path()) {
            let _ = std::fs::remove_dir_all(one.path());
        }
    }
}

pub fn live() -> std::sync::MutexGuard<'static, BTreeSet<PathBuf>> {
    LIVE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The folder of one run, that goes away with it.
pub struct Away<'a>(&'a Path);

impl<'a> Away<'a> {
    pub fn of(room: &'a Path) -> Self {
        live().insert(room.to_owned());
        Self(room)
    }
}

impl Drop for Away<'_> {
    fn drop(&mut self) {
        live().remove(self.0);
        // Windows holds the folder a moment more while the last of what was ended in it goes away.
        for _ in 0..20 {
            if std::fs::remove_dir_all(self.0).is_ok() || !self.0.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}
