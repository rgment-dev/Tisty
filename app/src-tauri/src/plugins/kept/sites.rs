use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use crate::kept_choice;
use crate::plugins::kept::own::{gone, unread};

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
    kept_choice::read(&file(private, id)).unwrap_or_default()
}

pub fn keep(private: &Path, id: &str, site: &str) -> tisty_core::Result<()> {
    kept_choice::changed(
        &file(private, id),
        &WRITING,
        |all: &mut BTreeSet<String>| {
            all.insert(site.to_owned());
        },
    )
}

pub fn withdraw(private: &Path, id: &str, site: &str) -> tisty_core::Result<()> {
    kept_choice::changed(
        &file(private, id),
        &WRITING,
        |all: &mut BTreeSet<String>| {
            all.remove(site);
        },
    )
}

/// With the ones the person gave it to connect to, which go when these do.
pub fn forget(private: &Path, id: &str) -> std::io::Result<()> {
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::kept::given_sites::forget(private, id)?;
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let at = file(private, id);
    gone(&unread(&at))?;
    gone(&at)
}

#[cfg(test)]
#[path = "sites_test.rs"]
mod tests;
