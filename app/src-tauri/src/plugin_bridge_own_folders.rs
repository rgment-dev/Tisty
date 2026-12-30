use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use tisty_core::config::Config;
use tisty_core::paths::{own_folders, own_settings};
use tisty_plugin::targets::inside;

use crate::platform::Current;

const APP: &str = "dev.rgdevment.tisty";

/// All that is Tisty's on this computer, as it is named and as it is on disk, so a link to it is no way in. It is
/// worked out the first time a place is judged: most calls judge none.
#[derive(Default)]
pub struct OwnFolders {
    all: OnceCell<Vec<PathBuf>>,
    seen: RefCell<BTreeMap<PathBuf, PathBuf>>,
    #[cfg(tisty_flag = "plugin_api_next")]
    marks: OnceCell<std::collections::BTreeSet<String>>,
}

impl OwnFolders {
    pub fn hold(&self, at: &Path) -> bool {
        self.named(at) || self.named(&self.real(at))
    }

    /// Whether it is in one of them under a name that is not theirs, as a share of this same computer.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub fn are(&self, at: &Path) -> bool {
        use tisty_platform::FileIdentity;
        let mark = |one: &Path| tisty_platform::Current.told_apart(one);
        let own = self.marks.get_or_init(|| {
            let all = self.all.get_or_init(all_here);
            all.iter().filter_map(|one| mark(one)).collect()
        });
        at.ancestors()
            .filter_map(mark)
            .any(|one| own.contains(&one))
    }

    /// Each of them by name, for whoever judges far more paths than can be resolved.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub fn all(&self) -> Vec<PathBuf> {
        self.all.get_or_init(all_here).clone()
    }

    fn named(&self, at: &Path) -> bool {
        self.all
            .get_or_init(all_here)
            .iter()
            .any(|one| inside(one, at))
    }

    // A walk asks for each file of a folder, so where the folder is gets worked out once.
    fn real(&self, at: &Path) -> PathBuf {
        let link = std::fs::symlink_metadata(at).is_ok_and(|meta| meta.file_type().is_symlink());
        match (at.parent(), at.file_name()) {
            (Some(folder), Some(name)) if !link => self
                .seen
                .borrow_mut()
                .entry(folder.to_owned())
                .or_insert_with(|| settled(folder))
                .join(name),
            _ => settled(at),
        }
    }
}

fn all_here() -> Vec<PathBuf> {
    use tisty_platform::Folders;
    let mut settings = own_settings();
    settings.dedup();
    let synced = settings.iter().flat_map(|file| laid_out_by(file));
    let kept = own_folders().into_iter().chain(Current.window_homes(APP));
    with_the_real(kept.collect())
        .into_iter()
        .chain(synced)
        .collect()
}

// The folder synced through is the person's own and may hold anything else, so only what Tisty writes in it counts.
// It may be on a network that is out of reach, so it is resolved once and not for each name.
fn laid_out_by(settings: &Path) -> Vec<PathBuf> {
    tisty_carrier::place_of(Config::sync_in(settings).as_ref())
        .map(|at| with_the_real(vec![at]))
        .unwrap_or_default()
        .iter()
        .flat_map(|at| tisty_carrier::LAID_OUT.map(|one| at.join(one)))
        .collect()
}

fn with_the_real(named: Vec<PathBuf>) -> Vec<PathBuf> {
    let real: Vec<PathBuf> = named.iter().map(|one| settled(one)).collect();
    named.into_iter().chain(real).collect()
}

// Links followed as far as the path is there: a file about to be written has none of its own yet.
pub fn settled(at: &Path) -> PathBuf {
    at.ancestors()
        .find_map(|there| {
            let real = there.canonicalize().ok()?;
            Some(real.join(at.strip_prefix(there).ok()?))
        })
        .unwrap_or_else(|| at.to_path_buf())
}

#[cfg(test)]
#[path = "plugin_bridge_own_folders_test.rs"]
mod tests;
