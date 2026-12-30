//! The copies Tisty kept of a file outside each time it wrote over it. They stay on this computer.

use std::path::{Path, PathBuf};

use serde_json::json;
use tisty_core::api::syncing::linked::{self, Kept, Origin};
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
    /// Which of its copies may be told of, by the documents they came from. None when it is all of them.
    pub given: Option<&'a dyn Fn(&Origin) -> bool>,
    /// Why its place does not open now, if it does not. The copies are Tisty's and are given all the same.
    pub away: Option<Refused>,
    /// What it says now, or none when it is not there.
    pub says: &'a dyn Fn() -> Result<Option<Vec<u8>>, Refused>,
}

/// What going back to a copy writes, and over what.
#[derive(Debug)]
pub(super) struct Coming {
    pub at: PathBuf,
    pub was: Option<Vec<u8>>,
    pub will: Vec<u8>,
    pub from: Origin,
    /// What the plugin is told of it once it is there.
    pub print: String,
}

impl Coming {
    /// Names this very change, so a yes holds for no other.
    pub fn over(&self) -> String {
        let was = self.was.as_deref().map(linked::printed).unwrap_or_default();
        let sides = [
            &*self.at.to_string_lossy(),
            &was,
            &linked::printed(&self.will),
        ]
        .join("\0");
        linked::printed(sides.as_bytes())
    }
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
        let mut all = linked::kept(self.home, self.at);
        if self.given.is_some() {
            all.retain(|one| self.copy(one.n).is_ok());
        }
        all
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
                first: one.pinned,
                by: None,
            })
        });
        Ok(Listed {
            items: items.collect::<Result<_, Fault>>()?,
            next,
        })
    }

    /// One it may not be told of is answered as one that is not there.
    fn copy(&self, n: u64) -> Result<(Vec<u8>, Origin), Fault> {
        let copy = linked::read_kept(self.home, self.at, n).map_err(|_| Refused::Missing)?;
        let from = linked::kept_from(self.home, self.at, n, &copy);
        match self.given.is_none_or(|given| given(&from)) {
            true => Ok((copy, from)),
            false => Err(Refused::Missing.into()),
        }
    }

    fn named(&self, version: &str) -> Result<(Vec<u8>, Origin), Fault> {
        self.copy(numbered(version).ok_or(Refused::Missing)?)
    }

    pub fn then(&self, version: &str) -> Result<Told, Fault> {
        Ok((self.words)(&self.named(version)?.0)?)
    }

    /// Only words: the person has to see what they say yes to, on each side.
    pub fn returning(&self, version: &str) -> Result<Coming, Fault> {
        if let Some(why) = self.away {
            return Err(why.into());
        }
        let was = (self.says)()?;
        let (will, from) = self.named(version)?;
        if let Some(was) = &was {
            (self.words)(was)?;
        }
        Ok(Coming {
            at: self.at.to_owned(),
            print: (self.words)(&will)?.print,
            was,
            will,
            from,
        })
    }

    /// Keeps what it says now, or gives a name to a copy. No cap takes one with a name, so they are few.
    pub fn keep(&self, version: Option<&str>, name: Option<&str>) -> Result<Thing, Fault> {
        // Also those it is not told of: they take room, and one may have the name of somebody else.
        let all = linked::kept(self.home, self.at);
        let failed = |_| Fault::from(Refused::Failed);
        let copy = match version {
            Some(version) => {
                let copy = numbered(version).ok_or(Refused::Missing)?;
                self.copy(copy)?;
                copy
            }
            None => {
                let from = linked::said_from(self.home, self.at);
                // Before it is looked for, or the answer would tell whether it is there.
                let of_nobody = None;
                if (self.given).is_some_and(|given| !given(from.as_ref().unwrap_or(&of_nobody))) {
                    return Err(Refused::Missing.into());
                }
                let now = (self.says)()?.ok_or(Refused::Missing)?;
                (self.words)(&now)?;
                if name.is_some() && named(&all) >= linked::KEPT_AT_MOST {
                    return Err(Refused::Full.into());
                }
                linked::keep(self.home, self.at, &now, from.as_ref()).map_err(failed)?
            }
        };
        if let Some(name) = name {
            let had = all.iter().find(|one| one.n == copy);
            match had.and_then(|one| one.name.as_deref()) {
                Some(had) if had == name => return self.thing(Some(copy)),
                // Whoever gave it that one may be another plugin, or the person.
                Some(_) => return Err(Refused::Unfit.into()),
                None if named(&all) >= linked::KEPT_AT_MOST => return Err(Refused::Full.into()),
                None => linked::name(self.home, self.at, copy, name).map_err(failed)?,
            }
        }
        self.thing(Some(copy))
    }

    pub fn now(&self) -> Result<Told, Fault> {
        let now = (self.says)()?.ok_or(Refused::Missing)?;
        Ok((self.words)(&now)?)
    }
}

fn named(all: &[Kept]) -> usize {
    all.iter().filter(|one| one.name.is_some()).count()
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
