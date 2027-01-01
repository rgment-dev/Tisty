//! The copies Tisty kept of a file outside each time it wrote over it. They stay on this computer.

use std::path::{Path, PathBuf};

use serde_json::json;
use tisty_core::api::syncing::linked::{self, Kept, Origin};
use tisty_plugin::calls::history::VersionCard;
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Listed, Refused};

use super::A_PAGE;
use super::compared::Told;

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
    pub given: &'a dyn Fn(&Origin) -> bool,
    /// Whether the plugin may read it, now or as it was. If not, it is not told which version one kept is.
    pub knows: bool,
    /// Why its place does not open now, if it does not. The copies are Tisty's and are given all the same.
    pub away: Option<Refused>,
    /// How the plugin names one: what it is and how many copies went before would say more than it is told.
    pub called: &'a dyn Fn(u64, Option<&Told>) -> String,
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
    fn thing(&self, version: Option<&str>) -> Result<Thing, Fault> {
        let mut said = json!({ "place": self.place });
        if let Some(version) = version {
            said["version"] = json!(version);
        }
        if let Some(file) = self.file {
            said["file"] = json!(file);
        }
        serde_json::from_value(said).map_err(|_| Refused::Failed.into())
    }

    /// Those it is told of, the latest first. Two that read the same once covered are one, dated as the first and
    /// saying what the last does: told apart, who writes there would learn whether it guessed what is covered.
    fn copies(&self) -> Vec<Copy> {
        let mut all: Vec<Copy> = Vec::new();
        for kept in linked::kept(self.home, self.at).into_iter().rev() {
            let Ok(copy) = self.copy(kept) else { continue };
            match all.iter_mut().find(|one| one.version == copy.version) {
                Some(first) => {
                    first.names.extend(copy.names);
                    (first.n, first.bytes, first.from) = (copy.n, copy.bytes, copy.from);
                }
                None => all.push(copy),
            }
        }
        all.reverse();
        all
    }

    pub fn listed(&self, after: Option<&str>) -> Result<Listed<VersionCard>, Fault> {
        let copies = self.copies();
        // With none to give, an empty list would say that Tisty never wrote there.
        if let Some(why) = self.away.filter(|_| copies.is_empty()) {
            return Err(why.into());
        }
        let from = match after {
            Some(said) => Mark::read(said)
                .ok_or_else(|| Fault::invalid("after"))?
                .from(&copies),
            None => 0,
        };
        let page = copies.iter().skip(from).take(A_PAGE);
        let next = page
            .clone()
            .next_back()
            .map(|last| Mark::of(last).to_string());
        let items = page.map(|one| {
            Ok(VersionCard {
                of: self.thing(Some(&one.version))?,
                // Whoever gave it one may be another plugin.
                name: None,
                at: one.at.to_string(),
                bytes: one.weighs,
                first: one.pinned,
                by: None,
            })
        });
        Ok(Listed {
            items: items.collect::<Result<_, Fault>>()?,
            next: next.filter(|_| copies.len() > from + A_PAGE),
        })
    }

    /// One it may not be told of is answered as one that is not there.
    fn copy(&self, kept: Kept) -> Result<Copy, Fault> {
        let bytes = linked::read_kept(self.home, self.at, kept.n).map_err(|_| Refused::Missing)?;
        let from = linked::kept_from(self.home, self.at, kept.n, &bytes);
        if !(self.given)(&from) {
            return Err(Refused::Missing.into());
        }
        let told = match (self.words)(&bytes) {
            Err(Refused::Cancelled) => return Err(Refused::Cancelled.into()),
            told => told.ok(),
        };
        let hides = told.as_ref().filter(|told| told.veiled > 0);
        Ok(Copy {
            version: (self.called)(kept.n, told.as_ref()),
            at: kept.at.unwrap_or_default(),
            // How much it weighs whole would say how long what is covered is.
            weighs: hides.map_or(kept.bytes, |told| told.covered.len() as u64),
            pinned: kept.pinned,
            names: kept.name.into_iter().collect(),
            n: kept.n,
            bytes,
            from,
        })
    }

    fn named(&self, version: &str) -> Result<Copy, Fault> {
        let mut all = self.copies().into_iter();
        let one = all.find(|one| one.version == version);
        one.ok_or_else(|| Refused::Missing.into())
    }

    pub fn then(&self, version: &str) -> Result<Told, Fault> {
        Ok((self.words)(&self.named(version)?.bytes)?)
    }

    /// Only words: the person has to see what they say yes to, on each side.
    pub fn returning(&self, version: &str) -> Result<Coming, Fault> {
        if let Some(why) = self.away {
            return Err(why.into());
        }
        let was = (self.says)()?;
        let Copy {
            bytes: will, from, ..
        } = self.named(version)?;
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
        let told = self.knows || version.is_some();
        let (version, n, names) = match version {
            Some(version) => {
                let copy = self.named(version)?;
                (copy.version, copy.n, copy.names)
            }
            None => {
                let from = linked::said_from(self.home, self.at);
                // Before it is looked for, or the answer would tell whether it is there.
                let of_nobody = None;
                if !(self.given)(from.as_ref().unwrap_or(&of_nobody)) {
                    return Err(Refused::Missing.into());
                }
                let now = (self.says)()?.ok_or(Refused::Missing)?;
                let says = (self.words)(&now)?;
                if name.is_some() && named(&all) >= linked::KEPT_AT_MOST {
                    return Err(Refused::Full.into());
                }
                let n = linked::keep(self.home, self.at, &now, from.as_ref()).map_err(failed)?;
                let version = (self.called)(n, Some(&says));
                // The same words may be in a copy it is not told of, whose name still stands.
                let had = all.iter().find(|one| one.n == n);
                let mut names: Vec<String> =
                    had.and_then(|one| one.name.clone()).into_iter().collect();
                names.extend(self.named(&version).into_iter().flat_map(|one| one.names));
                (version, n, names)
            }
        };
        if let Some(name) = name {
            match names.is_empty() {
                false if names.iter().any(|had| had == name) => {}
                // That it had one already would tell that the file did not change.
                false if !told => {}
                // Whoever gave it that one may be another plugin, or the person.
                false => return Err(Refused::Unfit.into()),
                true if named(&all) >= linked::KEPT_AT_MOST => return Err(Refused::Full.into()),
                true => linked::name(self.home, self.at, n, name).map_err(failed)?,
            }
        }
        self.thing(told.then_some(version.as_str()))
    }

    pub fn now(&self) -> Result<Told, Fault> {
        let now = (self.says)()?.ok_or(Refused::Missing)?;
        Ok((self.words)(&now)?)
    }
}

fn named(all: &[Kept]) -> usize {
    all.iter().filter(|one| one.name.is_some()).count()
}

/// One of its copies, or several that read the same once covered.
struct Copy {
    version: String,
    at: jiff::Timestamp,
    weighs: u64,
    pinned: bool,
    names: Vec<String>,
    n: u64,
    bytes: Vec<u8>,
    from: Origin,
}

/// Where a page ended, which holds though that copy is gone by the next.
struct Mark {
    at: i128,
    version: String,
}

impl Mark {
    fn of(one: &Copy) -> Self {
        Self {
            at: one.at.as_nanosecond(),
            version: one.version.clone(),
        }
    }

    fn read(said: &str) -> Option<Self> {
        let (at, version) = said.split_once('.')?;
        Some(Self {
            at: at.parse().ok()?,
            version: version.to_owned(),
        })
    }

    fn from(&self, all: &[Copy]) -> usize {
        let named = all.iter().position(|one| one.version == self.version);
        let older = || all.iter().position(|one| one.at.as_nanosecond() < self.at);
        named.map(|at| at + 1).or_else(older).unwrap_or(all.len())
    }
}

impl std::fmt::Display for Mark {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(to, "{}.{}", self.at, self.version)
    }
}

#[cfg(test)]
#[path = "filed_test.rs"]
mod tests;
