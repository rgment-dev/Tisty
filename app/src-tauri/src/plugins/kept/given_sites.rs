//! The sites a person gave a plugin to connect to, each by its exact scheme, name and port: what is kept on this
//! computer of what they said yes to.

use std::io::ErrorKind;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use url::Url;

use crate::{Answer, Refusal, Session, held};

/// As `Paths::plugin_given_sites` has it.
const KEPT: &str = "addon-given-sites";
const MOST: usize = 50;

fn locked<T>(one: &Mutex<T>) -> MutexGuard<'_, T> {
    one.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Given {
    /// Its scheme, its name and its port, and nothing after them.
    pub site: String,
    pub local: bool,
    /// The mark of the one certificate the person took for it.
    #[serde(default)]
    pub certificate: Option<String>,
    /// Where at home a name of the internet led when the person gave it. Whoever holds that name could point it at another device.
    #[serde(default)]
    pub only: Option<Vec<IpAddr>>,
}

fn file(private: &Path, id: &str) -> PathBuf {
    private.join(KEPT).join(format!("{id}.json"))
}

static WRITING: Mutex<()> = Mutex::new(());
static TAKEN_BACK: AtomicU64 = AtomicU64::new(0);

/// It moves each time a site may have been taken back, so whoever is sending looks again.
pub fn turn() -> u64 {
    TAKEN_BACK.load(Ordering::SeqCst)
}

// One that is there and cannot be read is never taken for an empty one: what the person gave would be written over.
pub fn read(private: &Path, id: &str) -> std::io::Result<Vec<Given>> {
    match std::fs::read(file(private, id)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(Into::into),
        Err(why) if why.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(why) => Err(why),
    }
}

pub fn changed<T>(
    private: &Path,
    id: &str,
    change: impl FnOnce(&mut Vec<Given>) -> Answer<T>,
) -> Answer<T> {
    let _one = locked(&WRITING);
    let unwritable = || Refusal::of("unwritable");
    let mut all = read(private, id).map_err(|_| unwritable())?;
    let told = change(&mut all)?;
    std::fs::create_dir_all(private.join(KEPT)).map_err(|_| unwritable())?;
    let said = serde_json::to_vec(&all).map_err(|_| unwritable())?;
    tisty_core::store::write_atomic(&file(private, id), &said).map_err(|_| unwritable())?;
    Ok(told)
}

pub fn keep(all: &mut Vec<Given>, new: Given) -> Answer<()> {
    all.retain(|one| one.site != new.site);
    if all.len() >= MOST {
        return Err(Refusal::of("sitesFull"));
    }
    all.push(new);
    all.sort_by(|one, other| one.site.cmp(&other.site));
    Ok(())
}

pub fn forget(private: &Path, id: &str) -> std::io::Result<()> {
    let _one = locked(&WRITING);
    let gone = match std::fs::remove_file(file(private, id)) {
        Err(why) if why.kind() != ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    };
    // Only now, or whoever is sending would look while it is still there and never again.
    TAKEN_BACK.fetch_add(1, Ordering::SeqCst);
    gone
}

/// Takes one back from the next send on, and from one under way.
pub fn take_back(private: &Path, id: &str, site: &str) -> Answer<()> {
    changed(private, id, |all| {
        all.retain(|one| one.site != site);
        Ok(())
    })?;
    TAKEN_BACK.fetch_add(1, Ordering::SeqCst);
    Ok(())
}

/// The names of those sites. With a list nobody can read there is none to name.
pub fn sites(private: &Path, id: &str) -> Vec<String> {
    let all = read(private, id).unwrap_or_default();
    all.into_iter().map(|one| one.site).collect()
}

pub fn site_of(address: &Url) -> String {
    address.origin().ascii_serialization()
}

/// What the person gave of the site of that address, if they did.
pub fn given(private: &Path, id: &str, address: &Url) -> Option<Given> {
    let site = site_of(address);
    let all = read(private, id).ok()?;
    all.into_iter().find(|one| one.site == site)
}

/// A port Tisty itself listens at now, which no plugin reaches.
pub fn is_tistys(at: &Url) -> bool {
    at.port_or_known_default()
        .is_some_and(tisty_carrier::loopback::listens_at)
}

// One that is gone has nothing here, and nothing is written anew for it.
pub(crate) fn private_of(session: &Mutex<Session>, id: &str) -> Answer<PathBuf> {
    let paths = held(session).paths.clone();
    tisty_plugin::approved::record(&paths.plugins(), id)
        .map(|_| paths.private())
        .ok_or_else(|| Refusal::of("gone"))
}

#[cfg(test)]
#[path = "given_sites_test.rs"]
mod tests;
