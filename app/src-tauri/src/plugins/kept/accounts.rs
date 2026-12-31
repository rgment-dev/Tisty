//! The accounts a person signed in to for a plugin: what each one is and where its key goes, noted here, and the key
//! itself only where the system keeps the secrets. Nothing here ever tells a key but to the request it goes with.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use ulid::Ulid;
use url::Url;
use zeroize::{Zeroize, Zeroizing};

use crate::reaching::{plugin_secrets, plugin_secrets_noted};

pub const MOST: usize = 20;
/// Renewed a little before it ends, or it would end on its way.
const AHEAD: i64 = 60;

fn locked<T>(one: &Mutex<T>) -> MutexGuard<'_, T> {
    one.lock().unwrap_or_else(PoisonError::into_inner)
}

static WRITING: Mutex<()> = Mutex::new(());
static RENEWING: Mutex<BTreeMap<Ulid, Arc<Mutex<()>>>> = Mutex::new(BTreeMap::new());

/// What the person saw and said yes to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// Where they signed in.
    pub at: Url,
    pub client: String,
    pub key_from: Url,
    /// The only sites its key goes to.
    pub sites: Vec<String>,
}

impl Account {
    pub fn service(&self) -> String {
        self.at.host_str().unwrap_or_default().to_owned()
    }
}

// Each key has a name of its own by chance, so two folders of Tisty on one computer never share one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Noted {
    entry: Ulid,
    #[serde(flatten)]
    account: Account,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Index {
    /// How many were ever made, so the name of one that is gone never comes to mean another.
    made: u32,
    accounts: BTreeMap<String, Noted>,
}

#[derive(Serialize, Deserialize)]
pub struct Keys {
    pub access: String,
    pub refresh: Option<String>,
    /// When `access` ends, in seconds, if the service said it.
    pub until: Option<i64>,
}

impl Drop for Keys {
    fn drop(&mut self) {
        self.access.zeroize();
        self.refresh.zeroize();
    }
}

/// Why there is no key to send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyless {
    /// The person signs in again, or never did.
    Gone,
    /// It may work later: the service or the system did not answer.
    Failed,
    /// The service answered with no key Tisty can send.
    Unfit,
    Stopped,
}

// Beside the secrets of the settings: two installs that share the person's folder seal each their own.
fn folder(private: &Path) -> PathBuf {
    plugin_secrets_noted(private).join("accounts")
}

fn file(private: &Path, id: &str) -> PathBuf {
    folder(private).join(format!("{id}.json"))
}

// One that is there and cannot be read is not the same as none: its keys would be left with no one to find them.
fn index(private: &Path, id: &str) -> std::io::Result<Index> {
    match std::fs::read(file(private, id)) {
        Ok(said) => serde_json::from_slice(&said).map_err(Into::into),
        Err(why) if why.kind() == ErrorKind::NotFound => Ok(Index::default()),
        Err(why) => Err(why),
    }
}

fn noted(private: &Path, id: &str, index: &Index) -> std::io::Result<()> {
    std::fs::create_dir_all(folder(private))?;
    let said = serde_json::to_vec(index)?;
    let noted = tisty_core::store::write_atomic(&file(private, id), &said);
    crate::plugins::kept::secrets::changed();
    noted.map_err(std::io::Error::other)
}

fn key(id: &str, entry: Ulid) -> String {
    format!("{id}-{entry}")
}

fn unsealed(why: tisty_carrier::Hitch) -> std::io::Error {
    std::io::Error::other(why.code())
}

fn seal(id: &str, entry: Ulid, keys: &Keys) -> std::io::Result<()> {
    let said = Zeroizing::new(serde_json::to_string(keys)?);
    let kept = plugin_secrets().map_err(unsealed)?;
    kept.write(&key(id, entry), &said).map_err(unsealed)
}

fn unseal(id: &str, entry: Ulid) -> Result<Keys, Keyless> {
    let kept = plugin_secrets().map_err(|_| Keyless::Failed)?;
    let said = match kept.read(&key(id, entry)) {
        Ok(Some(said)) => Zeroizing::new(said),
        Ok(None) | Err(tisty_carrier::Hitch::Lost) => return Err(Keyless::Gone),
        Err(_) => return Err(Keyless::Failed),
    };
    serde_json::from_str(&said).map_err(|_| Keyless::Gone)
}

fn let_loose(id: &str, entry: Ulid) -> std::io::Result<()> {
    let kept = plugin_secrets().map_err(unsealed)?;
    kept.forget(&key(id, entry)).map_err(unsealed)?;
    locked(&RENEWING).remove(&entry);
    Ok(())
}

pub fn all(private: &Path, id: &str) -> std::io::Result<BTreeMap<String, Account>> {
    let index = index(private, id)?;
    let told = index.accounts.into_iter();
    Ok(told.map(|(name, one)| (name, one.account)).collect())
}

/// Kept under a name of its own, which is all the plugin is told of it.
pub fn keep(private: &Path, id: &str, account: Account, keys: &Keys) -> std::io::Result<String> {
    let _one = locked(&WRITING);
    let mut index = index(private, id)?;
    if index.accounts.len() >= MOST {
        return Err(ErrorKind::StorageFull.into());
    }
    index.made += 1;
    let name = format!("a-{}", index.made);
    let entry = Ulid::generate();
    index
        .accounts
        .insert(name.clone(), Noted { entry, account });
    // Noted before it is sealed, so no key is ever kept that no one could find to let go.
    noted(private, id, &index)?;
    if let Err(why) = seal(id, entry, keys) {
        index.accounts.remove(&name);
        let _ = noted(private, id, &index);
        return Err(why);
    }
    Ok(name)
}

fn one(private: &Path, id: &str, name: &str) -> Result<Noted, Keyless> {
    let mut index = index(private, id).map_err(|_| Keyless::Failed)?;
    index.accounts.remove(name).ok_or(Keyless::Gone)
}

pub fn named(private: &Path, id: &str, name: &str) -> Result<Account, Keyless> {
    one(private, id, name).map(|one| one.account)
}

/// The key of that account as it is now. One that ends is renewed first, once and by one call at a time: a service that
/// changes the key that renews takes the second of two for a thief.
pub fn told(
    private: &Path,
    id: &str,
    name: &str,
    now: i64,
    renew: &dyn Fn(&Account, &str) -> Result<Keys, Keyless>,
) -> Result<Zeroizing<String>, Keyless> {
    let kept = one(private, id, name)?;
    let turn = Arc::clone(locked(&RENEWING).entry(kept.entry).or_default());
    let _turn = locked(&turn);
    let mut keys = unseal(id, kept.entry)?;
    if keys.until.is_none_or(|until| until > now + AHEAD) {
        return Ok(Zeroizing::new(keys.access.clone()));
    }
    let renewed = match keys.refresh.as_deref() {
        Some(refresh) => renew(&kept.account, refresh),
        None => Err(Keyless::Gone),
    };
    match renewed {
        Ok(mut new) => {
            if new.refresh.is_none() {
                new.refresh = keys.refresh.take();
            }
            sealed_again(private, id, name, kept.entry, &new)?;
            Ok(Zeroizing::new(new.access.clone()))
        }
        // The service turned it down for good, so it is of no use to anyone here.
        Err(Keyless::Gone) => {
            let _ = let_go(private, id, name);
            Err(Keyless::Gone)
        }
        Err(why) => Err(why),
    }
}

// Let go of while the service answered, there is no one left to let go of the new one.
fn sealed_again(
    private: &Path,
    id: &str,
    name: &str,
    entry: Ulid,
    keys: &Keys,
) -> Result<(), Keyless> {
    let _one = locked(&WRITING);
    match one(private, id, name) {
        Ok(kept) if kept.entry == entry => seal(id, entry, keys).map_err(|_| Keyless::Failed),
        _ => Err(Keyless::Gone),
    }
}

/// Signed in to again, those of the same service that go elsewhere than it does now are of no more use.
pub fn outgrown(private: &Path, id: &str, now: &Account) -> std::io::Result<()> {
    let mut old = all(private, id)?.into_iter().filter(|(_, one)| {
        one.at == now.at && (one.key_from != now.key_from || one.sites != now.sites)
    });
    old.try_for_each(|(name, _)| let_go(private, id, &name))
}

pub fn let_go(private: &Path, id: &str, name: &str) -> std::io::Result<()> {
    let _one = locked(&WRITING);
    let mut index = index(private, id)?;
    let Some(gone) = index.accounts.remove(name) else {
        return Ok(());
    };
    let_loose(id, gone.entry)?;
    noted(private, id, &index)
}

/// Every account of one plugin. One that never had any asks the system nothing.
pub fn forget(private: &Path, id: &str) -> std::io::Result<()> {
    let _one = locked(&WRITING);
    let at = file(private, id);
    let said = match std::fs::read(&at) {
        Err(why) if why.kind() == ErrorKind::NotFound => return Ok(()),
        said => said?,
    };
    // One that says nothing names nothing, and must not keep its plugin from being removed.
    let index: Index = serde_json::from_slice(&said).unwrap_or_default();
    for one in index.accounts.values() {
        let_loose(id, one.entry)?;
    }
    std::fs::remove_file(at)?;
    crate::plugins::kept::secrets::changed();
    // Only once it is empty.
    let _ = std::fs::remove_dir(folder(private));
    Ok(())
}

/// Which plugins have any noted here.
pub fn whose(private: &Path) -> Vec<String> {
    let Ok(all) = std::fs::read_dir(folder(private)) else {
        return Vec::new();
    };
    all.flatten()
        .filter_map(|one| {
            let name = one.file_name();
            name.to_str()?.strip_suffix(".json").map(str::to_owned)
        })
        .collect()
}

#[cfg(test)]
#[path = "accounts_test.rs"]
mod tests;
