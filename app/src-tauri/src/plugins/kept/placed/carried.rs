//! The folders a plugin worked in before places had names, kept as places of theirs.

use std::collections::BTreeSet;
use std::path::Path;

use tisty_core::Paths;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::files::{PlaceKind, PlaceUse};
use tisty_plugin::record::Installed;

use super::led::{Called, Look};
use super::standing::Here;
use super::worked::{Books, WSL, worked};
use super::{MIRRORS, OF_THE_OLD_ROUND, changed, granted, kept, may, read};
use crate::plugins::kept::synced::whose;
use crate::wiring::places::Registered;

/// A folder the person already let a plugin work in, before places had names.
pub struct Used {
    pub name: String,
    /// What the plugin suggests it by.
    pub at: String,
    pub uses: Vec<PlaceUse>,
    pub inside: Option<Registered>,
}

/// Keeps each folder Agents worked in before as the place it would be had the person been asked, and says the names it
/// kept. It asks nobody, so it is for what Tisty itself carries over, and no call of a plugin nor of the window leads
/// here. Doing it again keeps only what could not be seen before.
#[cfg_attr(
    not(tisty_flag = "plugin_api_next"),
    expect(dead_code, reason = "what carries over the folders of before calls it")
)]
pub fn keep_used(
    here: &Here<'_>,
    record: &Installed,
    (paths, machine): (&Paths, &str),
    called: Called<'_>,
) -> Result<Vec<String>, Refused> {
    if !is_agents(record) {
        return Ok(Vec::new());
    }
    let private = paths.private();
    let books = Books {
        data: paths.data(),
        mirrors: &private.join(MIRRORS),
        machine,
    };
    let used = worked(here, record, books)?;
    used_here(here, record, (&private, called), &used)
}

/// Another plugin that took its id has none of its yes.
fn is_agents(record: &Installed) -> bool {
    record.id == OF_THE_OLD_ROUND && !whose(record).loose
}

pub(super) fn used_here(
    here: &Here<'_>,
    record: &Installed,
    (private, called): (&Path, Called<'_>),
    used: &[Used],
) -> Result<Vec<String>, Refused> {
    let mut new = Vec::new();
    for one in used {
        may(
            &|id| granted(record, id),
            &one.uses,
            PlaceKind::Folder,
            false,
        )?;
        let look = Look {
            here,
            called,
            kind: PlaceKind::Folder,
            uses: &one.uses,
            endings: &[],
        };
        let named = (one.name.as_str(), one.at.as_str(), None);
        let found = look.suggested(named, one.inside.as_ref(), &mut BTreeSet::new());
        new.extend(
            found
                .into_iter()
                .filter(|led| led.distro.is_none() || holds(record, WSL))
                .find(|led| led.at.is_dir()),
        );
    }
    let had = read(private, &record.id)?;
    // What the person chose under that name since then is what stands.
    new.retain(|one| had.get(&one.id).is_none());
    if new.is_empty() {
        return Ok(Vec::new());
    }
    changed(private, &record.id, |all| {
        new.retain(|one| all.get(&one.id).is_none());
        Ok(kept(all, new, None)?
            .into_iter()
            .map(|one| one.id)
            .collect())
    })
}

#[cfg(test)]
#[path = "carried_test.rs"]
mod tests;
