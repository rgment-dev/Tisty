use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

const SITES: &str = "addon-sites";
/// Longer than this, the way to a page may say more than which page it is.
const LONGEST_PLAIN: usize = 120;
static WRITING: Mutex<()> = Mutex::new(());

fn file(private: &Path, id: &str) -> PathBuf {
    private.join(SITES).join(format!("{id}.json"))
}

/// The site of an address that says no more than which page to open. Any other is shown each time it is opened.
pub fn plain(address: &url::Url) -> Option<String> {
    let bare = matches!(address.scheme(), "http" | "https")
        && address.query().is_none()
        && address.fragment().is_none()
        && address.username().is_empty()
        && address.password().is_none()
        && address.port().is_none()
        && address.as_str().len() <= LONGEST_PLAIN;
    let site = address.host_str().filter(|_| bare)?;
    Some(site.to_owned())
}

/// Those the person lets this plugin open without asking. What cannot be read lets none.
pub fn always(private: &Path, id: &str) -> BTreeSet<String> {
    std::fs::read(file(private, id))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn keep(private: &Path, id: &str, site: &str) -> tisty_core::Result<()> {
    changed(private, id, |all| {
        all.insert(site.to_owned());
    })
}

pub fn withdraw(private: &Path, id: &str, site: &str) -> tisty_core::Result<()> {
    changed(private, id, |all| {
        all.remove(site);
    })
}

fn changed(
    private: &Path,
    id: &str,
    change: impl FnOnce(&mut BTreeSet<String>),
) -> tisty_core::Result<()> {
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut all = always(private, id);
    change(&mut all);
    std::fs::create_dir_all(private.join(SITES))?;
    let said = serde_json::to_vec(&all).map_err(std::io::Error::from)?;
    tisty_core::store::write_atomic(&file(private, id), &said)
}

/// With the ones the person gave it to connect to, which go when these do.
pub fn forget(private: &Path, id: &str) -> std::io::Result<()> {
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::kept::given_sites::forget(private, id)?;
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    match std::fs::remove_file(file(private, id)) {
        Err(why) if why.kind() != ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

#[cfg(test)]
#[path = "sites_test.rs"]
mod tests;
