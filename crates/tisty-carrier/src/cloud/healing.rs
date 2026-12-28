use std::path::Path;

use tisty_core::witness::{self, Fact, channel};

use super::histories::written_in;
use super::index::{Index, Mirrored, digest_of, path_of};
use super::sealing::opens_one;
use crate::sealed::stays_plain;
use crate::{Here, Remote, STORE, Seen};

const TRIED: usize = 3;

/// What this round sends again, and what was known of it before.
pub(super) struct Healing {
    damaged: Seen,
    before: Option<Mirrored>,
}

/// A history only this computer writes, damaged up there, is sent again over the revision that does not open.
pub(super) fn ours_sent_again(
    remote: &dyn Remote,
    tree: &Path,
    index: &mut Index,
    here: &Here,
) -> Vec<Healing> {
    let mut healing = Vec::new();
    let ours: Vec<Seen> = index
        .owed
        .values()
        .filter(|one| written_in(&one.name).is_some_and(|(who, _)| writes_here(who, here)))
        .cloned()
        .collect();
    let mut key_opens = None;
    for owed in ours {
        if !reaches_as_far(tree, index, here, &owed) {
            continue;
        }
        let Ok(Some(damaged)) = remote.damaged(&owed.name) else {
            continue;
        };
        if damaged.revision != owed.revision
            || !*key_opens.get_or_insert_with(|| something_opens(remote, index))
        {
            continue;
        }
        witness::warn(
            channel::CLOUD,
            "a history of this computer was damaged in the cloud, so it is sent again",
            &[("at", Fact::Id(damaged.name.clone()))],
        );
        index.owed.remove(&damaged.name);
        let before = index
            .tree
            .insert(damaged.name.clone(), unlike_any(damaged.clone()));
        healing.push(Healing { damaged, before });
    }
    healing
}

/// A round cut short may not have copied the history to the mirror, and what sends next would send an older one.
pub(super) fn owed_again(index: &mut Index, healing: Vec<Healing>) {
    for Healing { damaged, before } in healing {
        let name = damaged.name.clone();
        if index.tree.get(&name) != Some(&unlike_any(damaged.clone())) {
            continue;
        }
        match before {
            Some(before) => index.tree.insert(name.clone(), before),
            None => index.tree.remove(&name),
        };
        index.owed.entry(name).or_insert(damaged);
    }
}

fn writes_here(who: &str, here: &Here) -> bool {
    std::iter::once(&here.device)
        .chain(&here.agent)
        .any(|one| one.eq_ignore_ascii_case(who))
}

// A computer put back from an old copy may hold less than what was sent, and nothing up there can tell it so.
fn reaches_as_far(tree: &Path, index: &Index, here: &Here, owed: &Seen) -> bool {
    let mirrored = index
        .tree
        .get(&owed.name)
        .filter(|kept| {
            path_of(tree, &owed.name)
                .is_some_and(|at| digest_of(&at).as_ref() == Some(&kept.digest))
        })
        .map(|kept| kept.len);
    let own = written_in(&owed.name)
        .filter(|(who, _)| who.eq_ignore_ascii_case(&here.device))
        .filter(|(who, _)| {
            tisty_core::store::check_device(&here.data.join(STORE).join(who)).is_ok()
        })
        .and_then(|_| path_of(&here.data, &owed.name))
        .and_then(|at| std::fs::metadata(at).ok())
        .map(|meta| meta.len());
    mirrored.max(own).is_some_and(|len| len >= owed.bytes)
}

// A file that does not open looks the same as one read with another key, so another has to open first.
fn something_opens(remote: &dyn Remote, index: &Index) -> bool {
    let folds = remote.limits().folds_case;
    let mut others: Vec<&Seen> = index
        .tree
        .values()
        .map(|kept| &kept.seen)
        .filter(|one| !stays_plain(&one.name, folds) && !index.owed.contains_key(&one.name))
        .collect();
    others.sort_by_key(|one| one.bytes);
    others.truncate(TRIED);
    matches!(opens_one(remote, &others), Ok(Some(true)))
}

// With nothing of it known here, the push takes whatever the mirror holds for new.
fn unlike_any(seen: Seen) -> Mirrored {
    Mirrored {
        seen,
        len: 0,
        stamp: 0,
        digest: String::new(),
    }
}
