use semver::Version;

use crate::Refusal;
use crate::contributes::Contributes;
use crate::icons;
use crate::manifest::Permission;
use crate::permission::{Rule, TABLE};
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
    let chosen = |root: &Stands| *root == Stands::Chosen;
    let what = permission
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
            let mut icons = icons::of(contributes).chain(icon);
            icons.any(icons::of_its_own).then_some("an icon of its own")
        });
    #[cfg(tisty_flag = "plugin_api_next")]
    let what = what.or_else(|| {
        let mut blocks = contributes.blocks.iter();
        blocks
            .any(|one| crate::fences::open_to_any(&one.language))
            .then_some("a block of a language that is nobody's")
    });
    match what {
        Some(what) => Err(Refusal::ApiBehind { what, api: BY }),
        None => Ok(()),
    }
}

#[cfg(all(test, tisty_flag = "plugin_api_next"))]
#[path = "brought_test.rs"]
mod tests;
