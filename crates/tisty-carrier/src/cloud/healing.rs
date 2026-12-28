use std::path::Path;

use tisty_core::attach::printed;
use tisty_core::store::{is_closed, left_over, segments_in, write_atomic};
use tisty_core::witness::{self, Fact, channel};

use super::histories::written_in;
use super::index::{Index, Mirrored, path_of};
use super::mirror::mirrored;
use super::sealing::opens_one;
use crate::sealed::stays_plain;
use crate::{Here, Remote, STORE, Seen};

const TRIED: usize = 3;
const LIVE: &str = "active.tisty";

/// What this round sends again, and what was known of it before.
pub(super) struct Healing {
    damaged: Seen,
    before: Option<Mirrored>,
}

enum Held {
    Mirrored,
    Here,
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
    for damaged in ours {
        if lacks_a_closed_one(index, here, &damaged) {
            continue;
        }
        let held = if still_mirrored(tree, index, &damaged) {
            Held::Mirrored
        } else if reaches_as_far(index, here, &damaged) {
            Held::Here
        } else {
            continue;
        };
        if !*key_opens.get_or_insert_with(|| key_opens_there(remote, index))
            || !matches!(remote.damaged(&damaged), Ok(true))
            || (matches!(held, Held::Here) && !laid(tree, here, &damaged))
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

// Put back from before a segment closed, this computer never had the live one that is damaged there.
fn lacks_a_closed_one(index: &Index, here: &Here, damaged: &Seen) -> bool {
    let Some((who, _)) = written_in(&damaged.name) else {
        return true;
    };
    let dir = here.data.join(STORE).join(who);
    index
        .tree
        .keys()
        .chain(index.owed.keys())
        .filter_map(|name| written_in(name))
        .any(|(of, leaf)| of == who && is_closed(leaf) && !dir.join(leaf).is_file())
}

// A live segment already inside a closed one is from before it, whatever it weighs.
fn spent(dir: &Path, leaf: &str) -> bool {
    let live = dir.join(leaf);
    leaf == LIVE
        && std::fs::read(&live)
            .is_ok_and(|said| segments_in(dir).is_ok_and(|all| left_over(&all, &live, &said)))
}

// A history only grows, so what was last sent still opens the file it went into, or the segment that file closed as.
fn still_mirrored(tree: &Path, index: &Index, damaged: &Seen) -> bool {
    let Some((kept, at)) = index
        .tree
        .get(&damaged.name)
        .filter(|kept| kept.len >= damaged.bytes)
        .zip(path_of(tree, &damaged.name))
    else {
        return false;
    };
    let segments = at
        .parent()
        .filter(|_| damaged.name.ends_with(".tisty"))
        .and_then(|dir| segments_in(dir).ok())
        .unwrap_or_default();
    at.is_file()
        && !at
            .parent()
            .is_some_and(|dir| written_in(&damaged.name).is_some_and(|(_, leaf)| spent(dir, leaf)))
        && std::iter::once(&at)
            .chain(&segments)
            .any(|one| opens_with(one, kept))
}

fn opens_with(at: &Path, kept: &Mirrored) -> bool {
    usize::try_from(kept.len).is_ok_and(|len| {
        std::fs::read(at).is_ok_and(|said| {
            said.get(..len)
                .is_some_and(|sent| printed(sent) == kept.digest)
        })
    })
}

// Nothing damaged tells how far it reached, so what is known of it does: what was last sent, its size, and the segments closed there.
fn reaches_as_far(index: &Index, here: &Here, damaged: &Seen) -> bool {
    let Some((who, leaf)) = written_in(&damaged.name) else {
        return false;
    };
    let dir = here.data.join(STORE).join(who);
    let Ok(segments) = segments_in(&dir) else {
        return false;
    };
    let there = |leaf: &str| {
        let name = format!("{STORE}/{who}/{leaf}");
        index.tree.contains_key(&name) || index.owed.contains_key(&name)
    };
    let closed: Vec<&str> = segments
        .iter()
        .filter_map(|at| at.file_name()?.to_str())
        .filter(|leaf| is_closed(leaf))
        .collect();
    if spent(&dir, leaf) || tisty_core::store::check_device(&dir).is_err() {
        return false;
    }
    let weighs = |leaf: &str| std::fs::metadata(dir.join(leaf)).ok().map(|one| one.len());
    // The live one there closed here since.
    let closed_since = closed
        .iter()
        .find(|one| leaf == LIVE && !there(one))
        .and_then(|one| weighs(one));
    let sent = index.tree.get(&damaged.name).map_or(0, |kept| kept.len);
    weighs(leaf)
        .map(|own| own.max(closed_since.unwrap_or(0)))
        .is_some_and(|len| len >= damaged.bytes.max(sent))
}

// Laid whole in the mirror, so what goes up is what was measured here and no segment goes without the ones before it.
fn laid(tree: &Path, here: &Here, damaged: &Seen) -> bool {
    let Some((who, damaged_leaf)) = written_in(&damaged.name) else {
        return false;
    };
    let Ok(all) = std::fs::read_dir(here.data.join(STORE).join(who)) else {
        return false;
    };
    all.filter_map(|one| one.ok()).all(|one| {
        let named = one.file_name();
        let Some(leaf) = named.to_str() else {
            return true;
        };
        let name = format!("{STORE}/{who}/{leaf}");
        let Some(at) = path_of(tree, &name).filter(|_| mirrored(&name)) else {
            return true;
        };
        if leaf != damaged_leaf && at.exists() {
            return true;
        }
        let Ok(mut said) = std::fs::read(one.path()) else {
            return false;
        };
        if leaf == LIVE {
            said.truncate(
                said.iter()
                    .rposition(|one| *one == b'\n')
                    .map_or(0, |at| at + 1),
            );
        }
        // Lines of ours not sent yet may be only there, for the round to take back.
        if std::fs::read(&at).is_ok_and(|further| further.starts_with(&said)) {
            return true;
        }
        at.parent()
            .is_some_and(|dir| std::fs::create_dir_all(dir).is_ok())
            && write_atomic(&at, &said).is_ok()
    })
}

// A file that does not open looks the same as one read with another key, so another has to open first.
fn key_opens_there(remote: &dyn Remote, index: &Index) -> bool {
    let folds = remote.limits().folds_case;
    let sealed = |one: &&Seen| !stays_plain(&one.name, folds);
    let mut others: Vec<&Seen> = index
        .tree
        .values()
        .map(|kept| &kept.seen)
        .filter(sealed)
        .filter(|one| !index.owed.contains_key(&one.name))
        .collect();
    // With no other there, the mark of the cloud, asked before any round sends, already proved the key.
    if others.is_empty() {
        return index.owed.values().filter(sealed).count() == 1;
    }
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
