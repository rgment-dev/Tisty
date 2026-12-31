//! The fences Tisty draws itself: which of them it hands to a plugin, to whom, and to only one at a time.

use semver::Version;

use crate::Refusal;
use crate::api::NEXT;
use crate::brought;
use crate::contributes::{Block, Contributes};
use crate::reserved;
use crate::trust::Provenance;

/// The one fence of Tisty's own a plugin may take over.
pub const MERMAID: &str = "mermaid";
/// The short name the same fence goes by: whoever draws the one draws the other.
pub const MMD: &str = "mmd";
// Drawn by Tisty whatever is installed, so not even a plugin that goes by the name may claim one.
const NEVER_HANDED: &[&str] = &[MMD, "widget", "math"];

pub fn is_mermaid(language: &str) -> bool {
    language == MERMAID || language == MMD
}

pub fn never_handed(language: &str) -> bool {
    NEVER_HANDED.contains(&language)
}

#[cfg(tisty_flag = "plugin_api_next")]
const LONGEST_LANGUAGE: usize = 32;

/// A language that is nobody's, such as `csv` or `dot`: any plugin may offer to draw its blocks, and one does once the
/// person says which.
#[cfg(tisty_flag = "plugin_api_next")]
pub fn open_to_any(language: &str) -> bool {
    let told = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "+-#._".contains(c);
    language.len() <= LONGEST_LANGUAGE
        && language.starts_with(|c: char| c.is_ascii_lowercase())
        && language.chars().all(told)
        && !is_mermaid(language)
        && !never_handed(language)
}

/// Takes out the blocks of the languages that are nobody's, but for those the person has it draw.
#[cfg(tisty_flag = "plugin_api_next")]
pub fn left_to_chosen(contributes: &mut Contributes, draws: impl Fn(&str) -> bool) {
    let stays = |language: &str| !open_to_any(language) || draws(language);
    contributes.blocks.retain(|one| stays(&one.language));
    contributes
        .create
        .retain(|one| one.language.as_deref().is_none_or(stays));
}

pub fn claims(contributes: &Contributes) -> bool {
    contributes.blocks.iter().any(|one| one.language == MERMAID)
}

/// From 1.1 any plugin may offer, and one Tisty did not review draws only once the person says so.
pub fn may_claim(provenance: Provenance, api: &Version) -> bool {
    reviewed(provenance) || (NEXT && *api >= brought::BY)
}

/// The words of a document the person closed go to no other.
pub fn reviewed(provenance: Provenance) -> bool {
    provenance >= Provenance::Reviewed
}

/// Why one that may not claim it is turned away.
pub(crate) fn unclaimed() -> Refusal {
    match NEXT {
        true => Refusal::ApiBehind {
            what: "the mermaid blocks for a plugin Tisty did not review",
            api: brought::BY,
        },
        false => Refusal::ReviewedFence(MERMAID),
    }
}

/// The claim taken out of what a plugin adds, whatever its manifest says.
pub fn withheld(contributes: &mut Contributes) {
    contributes
        .blocks
        .retain(|one| one.language != MERMAID && one.language != MMD);
    contributes
        .create
        .retain(|one| !one.language.as_deref().is_some_and(is_mermaid));
}

/// The claim spelled out for each name its fence goes by, so what draws a block looks up only the name written.
pub fn spelled_out(contributes: &mut Contributes) {
    let Some(claimed) = contributes
        .blocks
        .iter()
        .find(|one| one.language == MERMAID)
        .cloned()
    else {
        return;
    };
    contributes.blocks.push(Block {
        language: MMD.to_owned(),
        ..claimed
    });
}

/// Who draws the fence among the open plugins that claim it. The one the person chose keeps it while it is installed,
/// even closed. With nobody chosen only Tisty's own takes it: another draws nothing until the person says so.
pub fn drawer<'a>(
    claimants: &[&'a str],
    chosen: Option<&str>,
    installed: impl Fn(&str) -> bool,
) -> Option<&'a str> {
    if let Some(chosen) = chosen {
        if let Some(open) = claimants.iter().find(|one| **one == chosen) {
            return Some(open);
        }
        if installed(chosen) {
            return None;
        }
    }
    claimants.iter().find(|one| reserved(one)).copied()
}

#[cfg(test)]
#[path = "fences_test.rs"]
mod tests;
