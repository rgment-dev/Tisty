use semver::Version;

use crate::Refusal;
use crate::accounts::{self, SIGN_IN};
use crate::bars;
use crate::contributes::Contributes;
use crate::icons;
use crate::manifest::{Permission, Reach, at_home};
use crate::permission::{Rule, TABLE, told_by};
use crate::programs_here::PROGRAMS;
use crate::stands::Stands;

/// The minor that brought all this.
pub(crate) const BY: Version = Version::new(1, 1, 0);

/// The version of the API that brought a permission, for those the first one lacked.
pub fn brought(rule: &Rule) -> Option<Version> {
    let first = TABLE.iter().any(|one| one.id == rule.id);
    (!first).then_some(BY)
}

// An older Tisty with that API would take the plugin, and lack what it stands on.
pub(crate) fn asked_for(
    api: &Version,
    permissions: &[Permission],
    contributes: &Contributes,
    icon: Option<&str>,
) -> Result<(), Refusal> {
    if *api >= BY {
        return Ok(());
    }
    let permission = permissions
        .iter()
        .find(|one| brought(one.rule).is_some())
        .map(|one| one.rule.id);
    let hears = permissions.iter().any(|one| match &one.reach {
        Reach::Event(kind) => told_by(kind).is_some(),
        _ => false,
    });
    let chosen = |root: &Stands| *root == Stands::Chosen;
    let what = permission
        .or_else(|| hears.then_some("a kind of notice"))
        .or_else(|| (contributes.trees.len() > 1).then_some("a second tree"))
        .or_else(|| {
            let mut trees = contributes.trees.iter().map(|one| &one.root);
            trees
                .any(chosen)
                .then_some("a tree over the folders chosen")
        })
        .or_else(|| {
            let mut cards = contributes.cards.iter().map(|one| &one.root);
            cards
                .any(chosen)
                .then_some("a card over the folders chosen")
        })
        .or_else(|| {
            let mut cards = contributes.cards.iter();
            cards
                .any(|one| one.root == Stands::Type)
                .then_some("a card over a type of document")
        })
        .or_else(|| {
            let mut creates = contributes.create.iter();
            creates
                .any(|one| one.language.is_none())
                .then_some("a document to start from")
        })
        .or_else(|| {
            let mut icons = icons::of(contributes).chain(icon);
            icons.any(icons::of_its_own).then_some("an icon of its own")
        });
    let what = what.or_else(|| {
        let mut blocks = contributes.blocks.iter();
        blocks
            .any(|one| crate::fences::open_to_any(&one.language))
            .then_some("a block of a language that is nobody's")
    });
    let what = what.or_else(|| {
        let mut waits = contributes.bars.iter().filter_map(|one| one.when.as_ref());
        waits
            .any(bars::When::looks)
            .then_some("an option for the documents or the folders it is for")
    });
    let what = what.or_else(|| {
        let mut bars = contributes.bars.iter();
        bars.any(|one| bars::names_its_folder(&one.title, one.at, one.when.as_ref()))
            .then_some("an option that names its folder")
    });
    match what {
        Some(what) => Err(Refusal::ApiBehind { what, api: BY }),
        None => Ok(()),
    }
}

/// The first API took such a name for one of the internet, and what was made for it still may.
pub(crate) fn none_at_home(api: &Version, permissions: &[Permission]) -> Result<(), Refusal> {
    if *api < BY {
        return Ok(());
    }
    let mut hosts = permissions.iter().flat_map(|one| match &one.reach {
        Reach::Hosts(lines) if one.rule.id == SIGN_IN => accounts::hosts(lines),
        Reach::Hosts(_) if one.rule.id == PROGRAMS => Vec::new(),
        Reach::Hosts(hosts) => hosts.clone(),
        _ => Vec::new(),
    });
    match hosts.find(|one| at_home(one)) {
        Some(host) => Err(Refusal::HomeHost(host)),
        None => Ok(()),
    }
}

#[cfg(test)]
#[path = "brought_test.rs"]
mod tests;
