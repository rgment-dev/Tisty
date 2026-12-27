//! What a process knows of a store once it has read it whole, so a checked write reads only what
//! was added since. Anything doubtful reads the whole history instead.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::{ACTIVE, Everything, NEWLINE, segments_in};
use crate::event::Op;
use crate::model::TaskId;
use crate::{Event, Result};

/// Why a checked write read the whole history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doubt {
    /// What it checks needs every event.
    Asked,
    /// This process has not read this store whole yet.
    First,
    /// The store does not hold the same files.
    Files,
    /// A file is not what was read with more after it.
    Rewritten,
    /// Something could not be listed, measured or read.
    Unread,
    /// Somebody erased the task, and only the whole history says whether that stood.
    Erased,
}

impl Doubt {
    pub(super) fn code(self) -> &'static str {
        match self {
            Doubt::Asked => "asked",
            Doubt::First => "first",
            Doubt::Files => "files",
            Doubt::Rewritten => "rewritten",
            Doubt::Unread => "unread",
            Doubt::Erased => "erased",
        }
    }
}

/// Enough to hold the last event, whose id and moment no other line repeats.
const LAST_BYTES: u64 = 512;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Stood {
    length: u64,
    written: Option<std::time::SystemTime>,
    ends_in: Vec<u8>,
}

type Marks = BTreeMap<PathBuf, Stood>;

#[derive(Debug, Clone, Default)]
pub(super) struct Known {
    stood: Marks,
    newest: Option<jiff::Timestamp>,
    erased: BTreeSet<TaskId>,
}

/// The stores this process has read whole, by their root.
static READ_WHOLE: Mutex<BTreeMap<PathBuf, Known>> = Mutex::new(BTreeMap::new());

impl Known {
    pub(super) fn newest(&self) -> Option<jiff::Timestamp> {
        self.newest
    }

    pub(super) fn erased(&self, id: TaskId) -> bool {
        self.erased.contains(&id)
    }

    fn learn(&mut self, events: &[Event]) {
        for one in events {
            self.newest = self.newest.max(Some(one.timestamp));
            if let Op::TaskDelete { id } = &one.op {
                self.erased.insert(*id);
            }
        }
    }
}

/// What this process knows of the store, with what was added since read into it.
pub(super) fn caught_up(root: &Path) -> std::result::Result<Known, Doubt> {
    let mut known = READ_WHOLE
        .lock()
        .ok()
        .and_then(|all| all.get(root).cloned())
        .ok_or(Doubt::First)?;
    let now = marks(root).map_err(|_| Doubt::Unread)?;
    if !now.keys().eq(known.stood.keys()) {
        return Err(Doubt::Files);
    }
    let mut fresh = Vec::new();
    for ((at, now), was) in now.iter().zip(known.stood.values()) {
        if now.length == was.length {
            // Its length alone never says that a file was written over.
            match now.written.is_some() && now == was {
                true => continue,
                false => return Err(Doubt::Rewritten),
            }
        }
        if !grew(at, was, now).map_err(|_| Doubt::Unread)? {
            return Err(Doubt::Rewritten);
        }
        crate::cache::seam("measured");
        let (events, reached) = super::read_tail_to(at, was.length).map_err(|_| Doubt::Unread)?;
        // Closed and begun again since it was measured: what was new is in another file now.
        if reached < now.length {
            return Err(Doubt::Rewritten);
        }
        fresh.extend(events);
    }
    known.learn(&fresh);
    known.stood = now;
    // Only over what still stands: a whole reading that failed meanwhile took it away.
    if let Ok(mut all) = READ_WHOLE.lock()
        && let Some(held) = all.get_mut(root)
    {
        held.clone_from(&known);
    }
    Ok(known)
}

/// The whole history, known to this process from here on only when all of it could be read.
pub(super) fn read_whole(root: &Path) -> Result<Vec<Event>> {
    let before = marks(root);
    let read = super::read_all_to(root);
    let known = match (&read, before) {
        (Ok(Everything { events, ends }), Ok(stood)) if covers(ends, &stood) => {
            let mut known = Known {
                stood,
                ..Known::default()
            };
            known.learn(events);
            Some(known)
        }
        _ => None,
    };
    if let Ok(mut all) = READ_WHOLE.lock() {
        match known {
            Some(known) => all.insert(root.to_path_buf(), known),
            None => all.remove(root),
        };
    }
    let Everything { mut events, .. } = read?;
    super::in_order(&mut events);
    Ok(events)
}

fn covers(ends: &[(PathBuf, u64)], stood: &Marks) -> bool {
    let segments = stood.keys().filter(|at| !is_count(at)).count();
    segments == ends.len()
        && ends
            .iter()
            .all(|(at, reached)| stood.get(at).is_some_and(|one| *reached >= one.length))
}

/// Only a live segment grows, and one that did still says at the old end what it said there.
fn grew(at: &Path, was: &Stood, now: &Stood) -> std::io::Result<bool> {
    Ok(is_live(at)
        && now.length > was.length
        && was.ends_in.last() == Some(&NEWLINE)
        && ending(&std::fs::File::open(at)?, was.length)? == was.ends_in)
}

fn ending(mut file: &std::fs::File, length: u64) -> std::io::Result<Vec<u8>> {
    use std::io::{Read, Seek};
    let window = length.min(LAST_BYTES);
    file.seek(std::io::SeekFrom::Start(length - window))?;
    let mut read = Vec::new();
    file.take(window).read_to_end(&mut read)?;
    Ok(read)
}

fn is_live(at: &Path) -> bool {
    at.file_name().is_some_and(|name| name == ACTIVE)
}

fn is_count(at: &Path) -> bool {
    at.extension().is_some_and(|kind| kind == "count")
}

/// Each segment is opened to be measured: a listing lags one another process still holds open, and
/// one that cannot be opened stops a write as reading it would.
fn marks(root: &Path) -> std::io::Result<Marks> {
    let mut found = Marks::new();
    for device in std::fs::read_dir(root)? {
        let device = device?;
        if !device.file_type()?.is_dir() {
            continue;
        }
        for at in segments_in(&device.path()).map_err(std::io::Error::other)? {
            if !is_live(&at) {
                let count = at.with_extension("count");
                match std::fs::metadata(&count) {
                    Ok(meta) => found.insert(count, stands(&meta, Vec::new())),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                    Err(e) => return Err(e),
                };
            }
            let file = std::fs::File::open(&at)?;
            let meta = file.metadata()?;
            let ends_in = match is_live(&at) {
                true => ending(&file, meta.len())?,
                false => Vec::new(),
            };
            found.insert(at, stands(&meta, ends_in));
        }
    }
    Ok(found)
}

fn stands(meta: &std::fs::Metadata, ends_in: Vec<u8>) -> Stood {
    Stood {
        length: meta.len(),
        written: meta.modified().ok(),
        ends_in,
    }
}

/// As a process that has read nothing yet.
#[cfg(test)]
pub(super) fn as_another_process(root: &Path) {
    if let Ok(mut all) = READ_WHOLE.lock() {
        all.remove(root);
    }
}

#[cfg(test)]
#[path = "known_test.rs"]
mod tests;
