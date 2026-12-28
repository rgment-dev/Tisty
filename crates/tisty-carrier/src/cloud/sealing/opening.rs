use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use super::super::budget::Metered;
use super::super::shelf::flat_name;
use super::{aside, ours_to_turn};
use crate::sealed::Opened;
use crate::{Hitch, Remote, Seen};

// Each one is brought whole to be opened, and one at a time a cloud of small documents would take hours.
const AT_ONCE: usize = 4;

pub(super) fn standing_twins(
    behind: &dyn Remote,
    sealed: &crate::Sealed<Metered>,
) -> Result<Vec<String>, Hitch> {
    let twins = twins_and_rest(behind, sealed)?.0;
    let last = last_that_open(sealed, &twins)?;
    let goes = twins.iter().map(|one| one.name.as_str());
    Ok(goes
        .filter(|name| !last.contains(name))
        .map(str::to_string)
        .collect())
}

pub(super) fn twins_and_rest(
    behind: &dyn Remote,
    kept: &dyn Remote,
) -> Result<(Vec<Seen>, usize), Hitch> {
    let folds = behind.limits().folds_case;
    let standing: BTreeMap<String, u64> = kept
        .list("")?
        .into_iter()
        .filter(|one| ours_to_turn(&one.name, folds))
        .map(|one| (one.name, one.bytes))
        .collect();
    let (twins, rest): (Vec<_>, Vec<_>) = behind
        .list("")?
        .into_iter()
        .filter(|one| ours_to_turn(&one.name, folds))
        .partition(|one| standing.get(&one.name) == Some(&one.bytes));
    Ok((twins, rest.len()))
}

/// Those whose sealed twin does not open, so the one in the clear may be the last that does.
pub(super) fn last_that_open<'a>(
    sealed: &crate::Sealed<Metered>,
    some: &'a [Seen],
) -> Result<BTreeSet<&'a str>, Hitch> {
    let next = AtomicUsize::new(0);
    let kept = Mutex::new(Ok(BTreeSet::new()));
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE.min(some.len()) {
            scope.spawn(|| {
                while let Some(one) = some.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let opens = twin_opens(sealed, &one.name);
                    let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
                    match (&mut *kept, opens) {
                        (Ok(_), Ok(true)) => {}
                        (Ok(kept), Ok(false)) => {
                            kept.insert(one.name.as_str());
                        }
                        (Ok(_), Err(hitch)) => {
                            *kept = Err(hitch);
                            break;
                        }
                        (Err(_), _) => break,
                    }
                }
            });
        }
    });
    kept.into_inner().unwrap_or_else(PoisonError::into_inner)
}

// One with no twin goes by what the list and the history said of it, as a document deleted since.
fn twin_opens(sealed: &crate::Sealed<Metered>, name: &str) -> Result<bool, Hitch> {
    let flat = flat_name(name).filter(|flat| flat != name);
    for twin in std::iter::once(name).chain(flat.as_deref()) {
        match aside::opened(sealed, twin, &mut std::io::sink()) {
            Ok(Opened::Whole(_)) => return Ok(true),
            Ok(Opened::Damaged(..)) | Err(Hitch::Broke(_)) => return Ok(false),
            Err(Hitch::Missing(_)) => {}
            Err(other) => return Err(other),
        }
    }
    Ok(true)
}
