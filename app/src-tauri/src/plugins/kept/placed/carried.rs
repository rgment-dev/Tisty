//! The folders a plugin worked in before places had names, kept as places of theirs.

use std::collections::BTreeSet;
use std::path::Path;

use tisty_plugin::calls::Refused;
use tisty_plugin::calls::files::{PlaceKind, PlaceUse};
use tisty_plugin::record::Installed;

use super::led::{Called, Look};
use super::standing::{self, Here, on_this_computer};
use super::{changed, granted, kept, may, private_of, read};

/// A folder the person already let a plugin work in, before places had names.
pub struct Used<'a> {
    pub name: &'a str,
    /// What the plugin suggests it by.
    pub at: &'a str,
    pub real: &'a Path,
    pub uses: &'a [PlaceUse],
}

/// Keeps those as the places they would be had the person been asked, and says the names it kept. It asks nobody, so
/// it is for what Tisty itself carries over, and no call of a plugin nor of the window leads here.
#[expect(dead_code, reason = "what carries over the folders of before calls it")]
pub fn keep_used(
    app: &tauri::AppHandle,
    record: &Installed,
    called: Called<'_>,
    used: &[Used<'_>],
) -> Result<Vec<String>, Refused> {
    let private = private_of(app);
    on_this_computer(|here| used_here(here, record, (&private, called), used))
        .ok_or(Refused::Failed)?
}

fn used_here(
    here: &Here<'_>,
    record: &Installed,
    (private, called): (&Path, Called<'_>),
    used: &[Used<'_>],
) -> Result<Vec<String>, Refused> {
    let mut new = Vec::new();
    for one in used {
        may(
            &|id| granted(record, id),
            one.uses,
            PlaceKind::Folder,
            false,
        )?;
        let look = Look {
            here,
            called,
            kind: PlaceKind::Folder,
            uses: one.uses,
            endings: &[],
        };
        let Ok(real) = one.real.canonicalize() else {
            continue;
        };
        new.extend(
            look.suggested((one.name, one.at, None), None, &mut BTreeSet::new())
                .into_iter()
                .find(|led| led.at.is_dir() && standing::same(&led.real, &real)),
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
