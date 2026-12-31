//! The services a plugin may ask the person to sign in to, as its manifest names them: where they sign in, where the key
//! comes from and the exact hosts it then goes to.

use std::collections::BTreeSet;

use serde::Deserialize;
use url::Url;

use crate::Refusal;
use crate::manifest::{Reach, at_home, host_well_formed};
use crate::permission::Rule;
use crate::record::{Grant, Installed};

pub const SIGN_IN: &str = "network.signIn";
pub const MOST: usize = 5;
pub const MOST_HOSTS: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    pub sign_in_at: Url,
    pub key_from: Url,
    pub hosts: Vec<String>,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SaidService {
    sign_in_at: String,
    key_from: String,
    hosts: Vec<String>,
}

/// An address of a service: https, on its own port, by its name and with nothing after its path, which Tisty writes.
pub fn address(said: &str) -> Option<Url> {
    let at = Url::parse(said).ok()?;
    let bare = at.username().is_empty()
        && at.password().is_none()
        && at.query().is_none()
        && at.fragment().is_none();
    let named = at.host_str().is_some_and(host_well_formed);
    (named && bare && at.scheme() == "https" && at.port().is_none()).then_some(at)
}

impl Service {
    fn of(said: &SaidService) -> Option<Self> {
        let hosts: BTreeSet<&String> = said.hosts.iter().collect();
        let fit = hosts.len() == said.hosts.len()
            && (1..=MOST_HOSTS).contains(&hosts.len())
            && hosts.iter().all(|one| host_well_formed(one));
        let (sign_in_at, key_from) = (address(&said.sign_in_at)?, address(&said.key_from)?);
        fit.then(|| Self {
            sign_in_at,
            key_from,
            hosts: hosts.into_iter().cloned().collect(),
        })
    }

    /// Whether it is the same one, whatever hosts each names.
    pub fn is(&self, sign_in_at: &Url, key_from: &Url) -> bool {
        self.sign_in_at == *sign_in_at && self.key_from == *key_from
    }

    fn covers(&self, asked: &Self) -> bool {
        self.is(&asked.sign_in_at, &asked.key_from)
            && asked.hosts.iter().all(|one| self.hosts.contains(one))
    }

    fn names(&self) -> impl Iterator<Item = &str> {
        let addresses = [&self.sign_in_at, &self.key_from];
        let named = addresses.into_iter().filter_map(|one| one.host_str());
        named.chain(self.hosts.iter().map(String::as_str))
    }

    // An address never holds a blank, nor does a host.
    fn line(&self) -> String {
        format!(
            "{} {} {}",
            self.sign_in_at,
            self.key_from,
            self.hosts.join(" ")
        )
    }

    fn read(line: &str) -> Option<Self> {
        let mut said = line.split(' ').map(str::to_owned);
        Self::of(&SaidService {
            sign_in_at: said.next()?,
            key_from: said.next()?,
            hosts: said.collect(),
        })
    }
}

/// Kept as lines among the hosts of a record: 1.61 opens no record with a reach it does not know, and one that goes back
/// to it and returns finds here what the person gave.
pub(crate) fn reach(rule: &'static Rule, said: &[SaidService]) -> Result<Reach, Refusal> {
    let unfitting = || Refusal::Unfitting {
        id: rule.id.to_owned(),
        field: "accounts",
    };
    let all: Option<Vec<Service>> = said.iter().map(Service::of).collect();
    let all = all.ok_or_else(unfitting)?;
    let apart: BTreeSet<&Url> = all.iter().map(|one| &one.sign_in_at).collect();
    if apart.len() != all.len() || !(1..=MOST).contains(&all.len()) {
        return Err(unfitting());
    }
    let lines: BTreeSet<String> = all.iter().map(Service::line).collect();
    Ok(Reach::Hosts(lines.into_iter().collect()))
}

/// Every host those lines name: where the person signs in, where the key comes from and where it goes.
pub(crate) fn hosts(lines: &[String]) -> Vec<String> {
    let all = lines.iter().filter_map(|line| Service::read(line));
    all.flat_map(|one| one.names().map(str::to_owned).collect::<Vec<_>>())
        .collect()
}

/// Service by service, so the key of one never goes to what was given for another.
pub(crate) fn covered(mine: &[String], asked: &[String]) -> bool {
    let read = |lines: &[String]| -> Option<Vec<Service>> {
        lines.iter().map(|one| Service::read(one)).collect()
    };
    let (Some(mine), Some(asked)) = (read(mine), read(asked)) else {
        return false;
    };
    asked
        .iter()
        .all(|asked| mine.iter().any(|one| one.covers(asked)))
}

fn among<'a>(grants: impl Iterator<Item = &'a Grant>) -> Vec<Service> {
    grants
        .filter(|one| one.id == SIGN_IN)
        .filter_map(|one| match &one.reach {
            Reach::Hosts(lines) => Some(lines),
            _ => None,
        })
        .flatten()
        .filter_map(|line| Service::read(line))
        .collect()
}

/// Those the person gave it and still holds.
pub fn given(record: &Installed) -> Vec<Service> {
    let held = record.granted.iter();
    let mut all = among(held.filter(|one| record.within_ceiling(one)));
    all.retain(|one| !one.names().any(at_home));
    all
}

pub fn declared(record: &Installed) -> Vec<Service> {
    among(record.declared.iter())
}

#[cfg(all(test, tisty_flag = "plugin_api_next"))]
#[path = "accounts_test.rs"]
mod tests;
