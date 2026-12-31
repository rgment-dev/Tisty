//! A file of a place the person chose, as something with versions. It takes what reading it takes.

use std::path::{Path, PathBuf};

use tisty_core::api::sharing::veiled::{Stopped, VeilKey, unnumbered};
use tisty_core::api::syncing::linked::{self, Origin};
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::files::PlaceUse;
use tisty_plugin::calls::things::{Inside, Thing};
use tisty_plugin::calls::{Cause, Fault, Refused};
use tisty_plugin::closed::{self, Shut};
use tisty_plugin::placed::{Placed, Places};
use tisty_plugin::record::Installed;

use super::Told;
use super::filed::{Coming, Filed};
use crate::plugin_bridge::lacks;
use crate::plugin_files;
use crate::plugin_placed;
use crate::plugin_placed::standing::same;

#[derive(Clone, Copy)]
pub(super) struct Named<'a> {
    pub place: &'a str,
    pub file: Option<&'a str>,
    pub version: Option<&'a str>,
}

pub(super) fn named(of: &Thing) -> Option<Named<'_>> {
    match of {
        Thing::Place {
            place,
            file,
            version,
        } => Some(Named {
            place: place.as_str(),
            file: file.as_ref().map(Inside::as_str),
            version: version.as_ref().map(|one| one.as_str()),
        }),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Wants {
    /// What Tisty kept of it, which only a place chosen for good has.
    Copies,
    /// What it says now, as any reading of it.
    Now,
}

/// Which of the copies of a file a plugin is told of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Which {
    /// But for those that came from a document it may not see so.
    OfDocs,
    /// The same, and only of a file that a mirror of its own keeps.
    OfItsMirrors,
}

/// The file in its place, and whether the place is still as it was given.
struct Found<'a> {
    file: &'a Filed<'a>,
    place: &'a Placed,
    root: PathBuf,
    still: &'a dyn Fn() -> Result<(), Fault>,
}

/// Finds the file and hands it over while it still is the plugin's to be asked for.
pub(super) struct Outside<'a> {
    pub private: &'a Path,
    pub mirrors: &'a Path,
    pub record: &'a Installed,
    pub for_once: &'a dyn Fn() -> Places,
    pub stopped: &'a dyn Fn() -> bool,
    /// Whether a document is one it may see so, or none when it is nowhere any more.
    pub reads: &'a dyn Fn(&str) -> Option<bool>,
    /// The documents its own mirrors keep in a file of that place.
    pub keeps: &'a dyn Fn(&str, &Path) -> Vec<String>,
}

impl Outside<'_> {
    pub fn on<T>(
        &self,
        named: &Named<'_>,
        wants: Wants,
        look: impl FnOnce(&Filed<'_>) -> Result<T, Fault>,
    ) -> Result<T, Fault> {
        self.found(named, wants, |found| {
            let told = look(found.file)?;
            (found.still)()?;
            Ok(told)
        })
    }

    /// What going back to that copy writes. With `over`, which names the change the person said yes to, it is written.
    pub fn returning(
        &self,
        named: &Named<'_>,
        version: &str,
        over: Option<&str>,
    ) -> Result<Coming, Fault> {
        self.found(named, Wants::Copies, |found| {
            let at = found.file.at;
            self.may_write(found.place, at)?;
            let coming = found.file.returning(version)?;
            (found.still)()?;
            let Some(over) = over else {
                return Ok(coming);
            };
            if coming.over() != over {
                return Err(Refused::Changed.into());
            }
            if linked::escapes(&found.root, at) {
                return Err(Refused::For(Cause::Link).into());
            }
            let was = coming.was.as_deref().map(linked::printed);
            linked::write_from(self.mirrors, at, &coming.will, Some(&was), &coming.from)
                .map_err(unwritten)?;
            Ok(coming)
        })
    }

    /// What another program runs or obeys takes a yes of its own when its place is chosen, and so does any writing.
    fn may_write(&self, place: &Placed, at: &Path) -> Result<(), Fault> {
        let given = |one: PlaceUse| place.uses.contains(&one);
        let (permission, takes) = match closed::path(at, false) {
            Some(Shut::Runs) => ("mirror.runnable", PlaceUse::Runnable),
            Some(Shut::Obeys) => ("mirror.obeyed", PlaceUse::Obeyed),
            _ if given(PlaceUse::Obeyed) => ("mirror.obeyed", PlaceUse::Obeyed),
            _ => ("mirror.out", PlaceUse::Out),
        };
        if !holds(self.record, permission) {
            return Err(lacks::of(self.record, permission).into());
        }
        match given(takes) {
            true => Ok(()),
            false => Err(Refused::Unapproved.into()),
        }
    }

    fn found<T>(
        &self,
        named: &Named<'_>,
        wants: Wants,
        look: impl FnOnce(&Found<'_>) -> Result<T, Fault>,
    ) -> Result<T, Fault> {
        let (private, record) = (self.private, self.record);
        let lasting = |one| plugin_placed::chosen_for(private, record, &[one], named.place);
        let given = || match wants {
            Wants::Copies => match lasting(PlaceUse::Read) {
                Ok(place) => Ok((place, Which::OfDocs)),
                // A mirror that brings what a file says already shows it.
                Err(why) => lasting(PlaceUse::In)
                    .map(|place| (place, Which::OfItsMirrors))
                    .map_err(|other| match holds(record, "files.read") {
                        false if holds(record, "mirror.in") => other,
                        _ => why,
                    }),
            },
            Wants::Now => {
                plugin_placed::to_read_among(private, record, &(self.for_once)(), named.place)
                    .map(|place| (place, Which::OfDocs))
            }
        };
        let as_given = given()?;
        let (place, which) = &as_given;
        let key = VeilKey::here(self.private).map_err(|_| Refused::Failed)?;
        let of = format!(
            "{}\0{}\0{}",
            self.record.id,
            named.place,
            named.file.unwrap_or("")
        );
        plugin_files::within(self.private, place, named.file, |one| {
            one.judged()?;
            let at = self.shelved_as(&one.at(), place);
            let name = at.file_name().unwrap_or_default().to_string_lossy();
            let words = |bytes: &[u8]| told_of(&key, &of, (&name, bytes), self.stopped);
            let called = |n: u64, told: Option<&Told>| called(&key, &of, n, told);
            // Asked again right before anything is given or written: it may have been taken back meanwhile.
            let still = || match given()? == as_given {
                true => Ok(one.judged()?),
                false => Err(Refused::Changed.into()),
            };
            let kept = || {
                let docs = (self.keeps)(named.place, &at);
                docs.iter().any(|doc| (self.reads)(doc) == Some(true))
            };
            // Every copy was once what that file said, so who may know what it says is told of the ones of nobody knows whom.
            let told = wants == Wants::Copies && (which == &Which::OfDocs || kept());
            let given = |from: &Origin| {
                let mut docs = from.iter().flatten();
                told && docs.all(|doc| (self.reads)(doc).unwrap_or(true))
            };
            let file = Filed {
                home: self.mirrors,
                at: &at,
                place: named.place,
                file: named.file,
                given: &given,
                called: &called,
                away: one.away(),
                words: &words,
                says: &|| one.says(),
            };
            look(&Found {
                file: &file,
                place,
                root: one.root(),
                still: &still,
            })
        })?
    }

    /// The path as whoever wrote there said it, which may have other capitals where the system tells none apart.
    fn shelved_as(&self, at: &Path, place: &Placed) -> PathBuf {
        let has = |one: &Path| !linked::kept(self.mirrors, one).is_empty();
        if place.distro.is_some() || has(at) {
            return at.to_owned();
        }
        let others = linked::shelved(self.mirrors).into_iter();
        let mut alike = others.filter(|one| same(one, at) && has(one));
        match (alike.next(), alike.next()) {
            (Some(only), None) => only,
            _ => at.to_owned(),
        }
    }
}

fn unwritten(why: linked::Fault) -> Refused {
    match why {
        linked::Fault::Changed => Refused::Changed,
        linked::Fault::Linked => Refused::For(Cause::Link),
        linked::Fault::TooBig => Refused::Unfit,
        linked::Fault::NoSuchBackup => Refused::Missing,
        linked::Fault::Io(_) => Refused::Failed,
    }
}

/// What some bytes of a file say, covered, and a print that says nothing of what is.
fn told_of(
    key: &VeilKey,
    of: &str,
    (name, bytes): (&str, &[u8]),
    stopped: Stopped<'_>,
) -> Result<Told, Refused> {
    let (covered, many) = plugin_files::covered(name, bytes, &key.seal(of), stopped)?;
    Ok(Told {
        print: match many {
            0 => key.print(of, bytes),
            _ => key.print(of, unnumbered(&covered).as_bytes()),
        },
        covered,
        veiled: u32::try_from(many).unwrap_or(u32::MAX),
    })
}

/// Its number would say how many copies there are, so none is named by it.
fn called(key: &VeilKey, of: &str, n: u64, told: Option<&Told>) -> String {
    let says = told.filter(|told| told.veiled > 0);
    let one = says.map_or_else(|| format!("#{n}"), |told| unnumbered(&told.covered));
    key.print(&format!("{of}\0version"), one.as_bytes())
}

#[cfg(test)]
#[path = "outside_test.rs"]
mod tests;
