use std::path::{Path, PathBuf};

use super::{contiguous, read_segment, segments_in, whole};
use crate::{Error, Event, Result};

pub fn read_all(store_root: impl AsRef<Path>) -> Result<Vec<Event>> {
    read_all_to(store_root.as_ref()).map(|Everything { mut events, .. }| {
        in_order(&mut events);
        events
    })
}

pub(crate) fn in_order(events: &mut Vec<Event>) {
    events.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
    events.dedup_by(|a, b| a.sort_key() == b.sort_key());
}

/// Every event as the files hold them, not yet in order, and how far into each segment the reading got.
pub(crate) struct Everything {
    pub events: Vec<Event>,
    pub ends: Vec<(PathBuf, u64)>,
}

pub(crate) fn read_all_to(root: &Path) -> Result<Everything> {
    let mut events = Vec::new();
    let mut ends = Vec::new();

    let devices = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Everything { events, ends });
        }
        Err(e) => return Err(Error::Io(e)),
    };

    for device in devices {
        let device = device?;
        if !device.file_type()?.is_dir() {
            continue;
        }

        let segments = segments_in(&device.path())?;
        contiguous(&segments)?;

        for segment in segments {
            let read = read_segment(&segment, &mut events)?;
            whole(&segment, &read)?;
            ends.push((segment, read.reached));
        }
    }

    Ok(Everything { events, ends })
}
