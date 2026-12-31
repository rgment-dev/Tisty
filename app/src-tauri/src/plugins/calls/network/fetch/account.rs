//! The account a request goes with: where its key may go, and the key for that one request.

use tisty_plugin::accounts::{SIGN_IN, Service};

use super::*;
use crate::plugins::kept::accounts::{self as accounts, Account, Keyless};
use crate::plugins::kept::trade;

fn refused(why: Keyless) -> Refused {
    match why {
        Keyless::Gone => Refused::Unfit,
        Keyless::Failed | Keyless::Unfit => Refused::Failed,
        Keyless::Stopped => Refused::Cancelled,
    }
}

/// The account a request names, by what the plugin knows it by, and the services the person gives it now.
#[derive(Debug, Clone)]
pub struct Named {
    pub name: String,
    pub given: Vec<Service>,
}

impl Named {
    /// The hosts any of its accounts may go to. Which ones that account has is looked at once it is found.
    pub fn hosts(&self, record: &Installed) -> Result<Vec<String>, Fault> {
        if !tisty_plugin::bridge::holds(record, SIGN_IN) {
            return Err(lacks::of(record, SIGN_IN).into());
        }
        let all = self.given.iter().flat_map(|one| one.hosts.iter().cloned());
        Ok(all.collect())
    }
}

/// A key of the plugin's own, or half an answer, never goes beside the key of an account.
pub fn alone(secret: bool, headers: &HeaderMap) -> Result<(), Fault> {
    if secret || headers.contains_key(AUTHORIZATION) {
        return Err(Fault::invalid("account"));
    }
    let beside = NEVER_BESIDE_A_SECRET.iter();
    match beside.clone().any(|one| headers.contains_key(*one)) {
        true => Err(Fault::invalid("headers")),
        false => Ok(()),
    }
}

/// The account a request names, if its key goes to that address: only where the person saw it would when they signed in,
/// and only while what they give the plugin still says the same.
pub fn open_to(private: &Path, asked: &Asked, named: &Named) -> Result<Account, Refused> {
    let account = accounts::named(private, &asked.plugin, &named.name).map_err(refused)?;
    let mut given = named.given.iter();
    let service = given
        .find(|one| one.is(&account.at, &account.key_from))
        .ok_or(Refused::Unfit)?;
    if !within(&service.hosts, &asked.url) {
        return Err(Refused::Lacks(lacks::Lacks::host()));
    }
    match within(&account.sites, &asked.url) {
        true => Ok(account),
        // Added since: they sign in again, and see it then.
        false => Err(Refused::Unfit),
    }
}

/// Its key, for the one host of that request.
pub fn keyed(private: &Path, asked: &Asked, named: &Named) -> Result<Key, Refused> {
    open_to(private, asked, named)?;
    let key = trade::key(private, &asked.plugin, &named.name).map_err(refused)?;
    Ok(Key {
        header: AUTHORIZATION,
        value: header_of(&How::Bearer, &key).ok_or(Refused::Failed)?,
        host: asked.url.host_str().ok_or(Refused::Failed)?.to_owned(),
        hidden: Hidden::of(&How::Bearer, &key),
    })
}

#[cfg(test)]
#[path = "account_test.rs"]
mod tests;
