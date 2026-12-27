use std::io::Write;

use tisty_share_proto::cloud::{MOST_TURNS, mark_turned};

use crate::sealed::{folder, is_folder};
use crate::{Expect, Hitch, Remote};

pub(crate) const MARK: &str = "sealed.mark";
const AT_MOST: u64 = 512;
const TRIES: usize = 3;

pub(crate) struct Found {
    /// None for one too big to be a mark.
    pub said: Option<Vec<u8>>,
    revision: String,
}

impl Found {
    pub fn done_with(&self) -> bool {
        self.said.as_deref() == Some(&mark_turned())
    }

    fn as_seen(&self) -> Option<&str> {
        Some(self.revision.as_str()).filter(|revision| !revision.is_empty())
    }
}

pub(crate) fn at(turned: u32) -> String {
    format!("{}/{MARK}", folder(turned))
}

pub(crate) fn is_one(name: &str) -> bool {
    name.split_once('/')
        .is_some_and(|(top, inside)| is_folder(top) && inside == MARK)
}

/// Whether what is about to go up only says that a key is done with, which no key makes.
pub(crate) fn says_done_with(name: &str, from: &std::path::Path) -> bool {
    let turned = mark_turned();
    is_one(name)
        && std::fs::metadata(from).is_ok_and(|one| one.len() == turned.len() as u64)
        && std::fs::read(from).is_ok_and(|said| said == turned)
}

/// The name inside of what is still there of the copy a key before this turn sealed. What Tisty did not write is no part
/// of it: it is left alone, and holds nothing back.
pub(crate) fn left_over(name: &str, turned: u32, folds: bool) -> Option<&str> {
    let (top, inside) = name.split_once('/')?;
    let before = (0..turned).any(|before| folder(before) == top);
    (before && crate::cloud::sealing::ours_to_turn(inside, folds)).then_some(inside)
}

// A provider may say any turn it likes, and each one costs a mark to read or to leave.
pub(crate) fn within(cloud: &str, turned: u32) -> Result<(), Hitch> {
    match turned <= MOST_TURNS {
        true => Ok(()),
        false => Err(Hitch::Barred(tisty_sync::Trouble::Shape(cloud.to_string()))),
    }
}

pub(crate) fn read(remote: &dyn Remote, at: &str) -> Result<Option<Found>, Hitch> {
    let Some(there) = remote.about(at)? else {
        return Ok(None);
    };
    let mut said = Vec::new();
    let said = match there.bytes > AT_MOST {
        true => None,
        false => match remote.fetch(at, 0, &mut said) {
            Ok(_) => Some(said),
            Err(Hitch::Missing(_)) => return Ok(None),
            Err(other) => return Err(other),
        },
    };
    Ok(Some(Found {
        said,
        revision: there.revision,
    }))
}

/// The one way a mark is written, or taken down with nothing to say: one of a key done with stays as it is for good,
/// or a build that still has that key would take the place for its own.
pub(crate) fn changed(
    remote: &dyn Remote,
    at: &str,
    found: Option<&Found>,
    to: Option<&[u8]>,
) -> Result<(), Hitch> {
    if found.is_some_and(Found::done_with) {
        return Ok(());
    }
    match (to, found) {
        (Some(said), found) => {
            let expect = match found.map(Found::as_seen) {
                None => Expect::Absent,
                Some(None) => Expect::Any,
                Some(Some(revision)) => Expect::Revision(revision.to_string()),
            };
            let held = crate::temp::Temp::new();
            let broke = |e: std::io::Error| Hitch::Broke(e.to_string());
            let mut file = held.create().map_err(broke)?;
            file.write_all(said).map_err(broke)?;
            drop(file);
            remote.put(at, &held.0, expect).map(|_| ())
        }
        (None, Some(found)) => match remote.delete(at, found.as_seen()) {
            Ok(()) | Err(Hitch::Missing(_)) => Ok(()),
            Err(other) => Err(other),
        },
        (None, None) => Ok(()),
    }
}

/// Whether it went: the mark of a key done with never does.
pub(crate) fn taken_down(remote: &dyn Remote, at: &str) -> Result<bool, Hitch> {
    let found = read(remote, at)?;
    changed(remote, at, found.as_ref(), None)?;
    Ok(found.is_some_and(|found| !found.done_with()))
}

/// Says for good that every key before this turn is done with.
pub(crate) fn retired(remote: &dyn Remote, cloud: &str, turned: u32) -> Result<(), Hitch> {
    within(cloud, turned)?;
    (0..turned).try_for_each(|before| done_with(remote, &at(before)))
}

fn done_with(remote: &dyn Remote, at: &str) -> Result<(), Hitch> {
    for _ in 0..=TRIES {
        let found = read(remote, at)?;
        if found.as_ref().is_some_and(Found::done_with) {
            return Ok(());
        }
        match changed(remote, at, found.as_ref(), Some(&mark_turned())) {
            Ok(()) | Err(Hitch::Changed(_)) => {}
            Err(other) => return Err(other),
        }
    }
    Err(Hitch::Broke(
        "the mark of a key left behind keeps changing".into(),
    ))
}
