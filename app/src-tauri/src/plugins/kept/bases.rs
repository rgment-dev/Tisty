//! Where the patterns a plugin was approved begin on this computer, and that no link is on the way to a file.

use std::path::{Path, PathBuf};

use tisty_platform::{Current, Facts, Folders};
use tisty_plugin::targets::{Bases, Case};

use crate::plugins::kept::own_folders::OwnFolders;

// No distribution: its home is known only by starting it, and its names keep their case.
pub fn with_bases_here<T>(run: impl FnOnce(&Bases<'_>) -> T) -> T {
    let home = Current.home();
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let own = OwnFolders::default();
    run(&Bases {
        home: home.as_deref(),
        wsl: &[],
        env: &env,
        own: &|at| own.hold(at),
        case: match Current::NAMES_FOLD_CASE {
            true => Case::Folded,
            false => Case::Kept,
        },
    })
}

fn is_link(at: &Path) -> bool {
    std::fs::symlink_metadata(at).is_ok_and(|meta| meta.file_type().is_symlink())
}

// The one rule on links every linked method keeps: none is followed from the base down to the file.
// The home folder may itself be a link; a folder a variable names is an app's own, so it may not.
pub fn linked_on_the_way(root: &Path, at: &Path, bases: &Bases<'_>) -> bool {
    let home = bases.home == Some(root);
    !at.starts_with(root)
        || at
            .ancestors()
            .take_while(|step| step.starts_with(root) && !(home && *step == root))
            .any(is_link)
}
