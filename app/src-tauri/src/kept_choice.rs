//! A file of this computer alone that holds what the person chose of one thing.

use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::plugins::kept::own::unread;

// One that is there and cannot be read now would be written over with nothing of what the person said before.
pub fn read<T: DeserializeOwned + Default>(at: &Path) -> std::io::Result<T> {
    match std::fs::read(at) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(why) => Err(why),
    }
}

/// Changed under a lock of its own, and written only when something of it did.
pub fn changed<T: DeserializeOwned + Default + Serialize + Clone + PartialEq>(
    at: &Path,
    choosing: &Mutex<()>,
    change: impl FnOnce(&mut T),
) -> tisty_core::Result<()> {
    let _one = choosing.lock().unwrap_or_else(PoisonError::into_inner);
    let was: T = read(at)?;
    let mut now = was.clone();
    change(&mut now);
    if now == was {
        return Ok(());
    }
    if let Some(folder) = at.parent() {
        std::fs::create_dir_all(folder)?;
    }
    // One that says nothing here is never written over: what the person chose may be nowhere else.
    if std::fs::read(at).is_ok_and(|was| serde_json::from_slice::<T>(&was).is_err()) {
        std::fs::rename(at, unread(at))?;
    }
    tisty_core::store::write_atomic(at, &serde_json::to_vec_pretty(&now)?)
}
