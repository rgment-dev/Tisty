//! The programs a plugin may ask about, as its manifest names them: whether each is on this computer, and nothing else.

use std::collections::BTreeSet;

use crate::Refusal;
use crate::manifest::Reach;
use crate::permission::Rule;
use crate::record::Installed;

pub const PROGRAMS: &str = "device.programs";
pub const MOST: usize = 20;
pub const LONGEST: usize = 64;

/// The bare name of a program, as it is typed: it says no folder, and never goes up to one.
pub fn well_formed(name: &str) -> bool {
    let fits = |one: char| one.is_ascii_alphanumeric() || "._+-".contains(one);
    name.len() <= LONGEST
        && name.starts_with(|one: char| one.is_ascii_alphanumeric() || one == '_')
        && !name.ends_with('.')
        && name.chars().all(fits)
}

/// Kept among the hosts of a record, as the accounts are: 1.61 opens no record with a reach it does not know.
pub(crate) fn reach(rule: &'static Rule, said: &[String]) -> Result<Reach, Refusal> {
    let names: BTreeSet<&String> = said.iter().collect();
    let apart: BTreeSet<String> = said.iter().map(|one| one.to_ascii_lowercase()).collect();
    let fit = apart.len() == said.len()
        && (1..=MOST).contains(&said.len())
        && said.iter().all(|one| well_formed(one));
    match fit {
        true => Ok(Reach::Hosts(names.into_iter().cloned().collect())),
        false => Err(Refusal::Unfitting {
            id: rule.id.to_owned(),
            field: "programs",
        }),
    }
}

/// Those the person agreed to and still does.
pub fn given(record: &Installed) -> BTreeSet<&str> {
    let held = record.granted.iter().filter(|one| one.id == PROGRAMS);
    held.filter(|one| record.within_ceiling(one))
        .filter_map(|one| match &one.reach {
            Reach::Hosts(names) => Some(names),
            _ => None,
        })
        .flatten()
        .map(String::as_str)
        .collect()
}

#[cfg(all(test, tisty_flag = "plugin_api_next"))]
#[path = "programs_here_test.rs"]
mod tests;
