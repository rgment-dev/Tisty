//! The copies Tisty kept of a file outside each time it wrote over it. They stay on this computer.

use std::path::Path;

use serde_json::json;
use tisty_core::api::syncing::linked::{self, Kept};
use tisty_plugin::calls::history::VersionCard;
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Listed, Refused};

use super::{A_PAGE, Told};

/// One file, by where its copies are. Whether they may be asked for is for whoever opens its place to say.
pub(super) struct Filed<'a> {
    pub home: &'a Path,
    /// As whoever kept the copies wrote it: said any other way, it has none.
    pub at: &'a Path,
    pub place: &'a str,
    pub file: Option<&'a str>,
    /// What some bytes of it say, and the same with every password and key covered.
    pub words: &'a dyn Fn(&[u8]) -> Result<Told, Refused>,
    /// Why its place does not open now, if it does not. The copies are Tisty's and are given all the same.
    pub away: Option<Refused>,
    /// What it says now, or none when it is not there.
    pub says: &'a dyn Fn() -> Result<Option<Vec<u8>>, Refused>,
}

impl Filed<'_> {
    pub fn thing(&self, copy: Option<u64>) -> Result<Thing, Fault> {
        let mut said = json!({ "place": self.place });
        if let Some(file) = self.file {
            said["file"] = json!(file);
        }
        if let Some(copy) = copy {
            said["version"] = json!(copy.to_string());
        }
        serde_json::from_value(said).map_err(|_| Refused::Failed.into())
    }

    fn copies(&self) -> Vec<Kept> {
        linked::kept(self.home, self.at)
    }

    pub fn listed(&self, after: Option<&str>) -> Result<Listed<VersionCard>, Fault> {
        let before = match after {
            Some(said) => numbered(said).ok_or_else(|| Fault::invalid("after"))?,
            None => u64::MAX,
        };
        let copies = self.copies();
        // With none to give, an empty list would say that Tisty never wrote there.
        if let Some(why) = self.away.filter(|_| copies.is_empty()) {
            return Err(why.into());
        }
        let mut left = copies.into_iter().filter(|one| one.n < before);
        let page: Vec<Kept> = left.by_ref().take(A_PAGE).collect();
        let next = page.last().filter(|_| left.next().is_some());
        let next = next.map(|last| last.n.to_string());
        let items = page.into_iter().map(|one| {
            Ok(VersionCard {
                of: self.thing(Some(one.n))?,
                // Whoever gave it one may be another plugin.
                name: None,
                at: one.at.unwrap_or_default().to_string(),
                bytes: one.bytes,
                by: None,
            })
        });
        Ok(Listed {
            items: items.collect::<Result<_, Fault>>()?,
            next,
        })
    }

    fn copy(&self, version: &str) -> Result<Vec<u8>, Fault> {
        let copy = numbered(version).ok_or(Refused::Missing)?;
        linked::read_kept(self.home, self.at, copy).map_err(|_| Refused::Missing.into())
    }

    pub fn then(&self, version: &str) -> Result<Told, Fault> {
        Ok((self.words)(&self.copy(version)?)?)
    }

    pub fn now(&self) -> Result<Told, Fault> {
        let now = (self.says)()?.ok_or(Refused::Missing)?;
        Ok((self.words)(&now)?)
    }
}

// A number has one way to be written, so one copy has one name.
fn numbered(said: &str) -> Option<u64> {
    said.parse()
        .ok()
        .filter(|copy: &u64| copy.to_string() == said)
}

#[cfg(test)]
#[path = "filed_test.rs"]
mod tests;
