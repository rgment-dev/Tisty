//! An installed plugin as it sits in the cache, read by the window and by the assistant's door alike.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use crate::Refusal;
use crate::archive::LIMITS;
use crate::given;
use crate::health::{HEALTH, Marks};
use crate::locale;
use crate::manifest::{self, Manifest, id_well_formed};
use crate::package::{Package, names_a_device};
use crate::record::{ARRIVED, Installed, PACKAGES, RECORDS, REMOVED, TURNED_OFF};

pub const DEEPEST: usize = 32;

#[derive(Default)]
struct Gathered {
    contents: BTreeMap<String, Vec<u8>>,
    bytes: u64,
}

fn not_a_package() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn gather(folder: &Path, under: &str, into: &mut Gathered) -> io::Result<()> {
    if under.matches('/').count() >= DEEPEST {
        return Err(not_a_package());
    }
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| not_a_package())?;
        let path = if under.is_empty() {
            name
        } else {
            format!("{under}/{name}")
        };
        let kind = entry.file_type()?;
        if kind.is_dir() {
            gather(&entry.path(), &path, into)?;
        } else if kind.is_file() {
            let size = entry.metadata()?.len();
            into.bytes += size;
            let over = into.contents.len() >= LIMITS.files
                || size > LIMITS.file_bytes
                || into.bytes > LIMITS.total_bytes;
            if over {
                return Err(not_a_package());
            }
            let bytes = std::fs::read(entry.path())?;
            if bytes.len() as u64 != size {
                return Err(not_a_package());
            }
            into.contents.insert(path, bytes);
        } else {
            return Err(not_a_package());
        }
    }
    Ok(())
}

// The id may come from a document or a page, and `con.json` is a device on Windows whatever its folder.
pub(crate) fn names_a_file(id: &str) -> bool {
    id_well_formed(id) && !names_a_device(id)
}

/// What the person approved of one plugin, or none when it is not installed here.
pub fn record(cache: &Path, id: &str) -> Option<Installed> {
    looked_for(cache, id).ok().flatten()
}

/// As `record`, telling one that is not installed from one that does not read now.
pub fn looked_for(cache: &Path, id: &str) -> io::Result<Option<Installed>> {
    if !names_a_file(id) {
        return Ok(None);
    }
    let bytes = match std::fs::read(cache.join(RECORDS).join(format!("{id}.json"))) {
        Ok(bytes) => bytes,
        Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(why) => return Err(why),
    };
    match Installed::read(&bytes).filter(|record| record.id == id) {
        Some(record) => Ok(Some(given::told(cache, record))),
        None => Err(not_a_package()),
    }
}

/// As `record`, from what was just read of it.
pub fn record_from(cache: &Path, bytes: &[u8]) -> Option<Installed> {
    Installed::read(bytes).map(|record| given::told(cache, record))
}

/// All that is installed here, whether or not it may open.
pub fn installed(cache: &Path) -> Vec<Installed> {
    let Ok(entries) = std::fs::read_dir(cache.join(RECORDS)) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let stem = path.file_stem()?.to_str()?.to_owned();
            let record = Installed::read(&std::fs::read(&path).ok()?)?;
            (path.extension()? == "json" && record.id == stem && id_well_formed(&record.id))
                .then(|| given::told(cache, record))
        })
        .collect()
}

/// The file that says the person turned this one off, or none for an id no plugin can have.
pub fn off_mark(cache: &Path, id: &str) -> Option<PathBuf> {
    names_a_file(id).then(|| cache.join(TURNED_OFF).join(id))
}

/// Turned off by the person, it stays installed and nothing opens it until they turn it on.
pub fn is_turned_off(cache: &Path, id: &str) -> bool {
    off_mark(cache, id).is_some_and(|mark| mark.exists())
}

/// Removed by the person: no start brings the installer's copy back until they ask for it.
pub fn is_removed(cache: &Path, id: &str) -> bool {
    names_a_file(id) && cache.join(REMOVED).join(id).exists()
}

/// Already met once in an installer, so its one chance to come with every permission given is spent.
pub fn has_arrived(cache: &Path, id: &str) -> bool {
    names_a_file(id) && cache.join(ARRIVED).join(id).exists()
}

/// Turned off or removed by the person, unlike one that Tisty stopped, paused or cannot run.
pub fn went(cache: &Path, id: &str) -> bool {
    is_turned_off(cache, id) || is_removed(cache, id)
}

/// Installed, and yet not to be opened: a mark keeps it out, or the person turned it off.
pub fn keeps_shut(cache: &Path, marks: &Marks, record: &Installed) -> bool {
    marks.keeps_out(record) || is_turned_off(cache, &record.id)
}

/// The package a folder holds, read within the limits of an archive.
pub fn laid(folder: &Path) -> Option<Package> {
    read(folder).ok()
}

fn read(folder: &Path) -> io::Result<Package> {
    let mut gathered = Gathered::default();
    gather(folder, "", &mut gathered)?;
    Package::from_contents(gathered.contents).map_err(|_| not_a_package())
}

// Its print is taken again from every file.
fn untouched(cache: &Path, record: &Installed) -> Option<Package> {
    laid(&cache.join(PACKAGES).join(&record.id)).filter(|package| package.print() == record.print)
}

/// Where the author of an approved package keeps it, whether or not this Tisty still reads the rest of its manifest.
pub fn repository(cache: &Path, record: &Installed) -> Option<String> {
    manifest::repository(untouched(cache, record)?.manifest())
}

/// Who made an approved package. None when its files are no longer the ones approved.
pub fn author(cache: &Path, record: &Installed) -> Option<String> {
    manifest::author_name(untouched(cache, record)?.manifest())
}

/// What an approved package calls itself in the person's language, whether or not this Tisty still opens it.
pub fn called(cache: &Path, record: &Installed, tongue: &str) -> Option<String> {
    locale::called(&untouched(cache, record)?, tongue)
}

/// Why this Tisty no longer reads an approved package whose files are all as they were. None when it does, or when they changed.
pub fn refused(cache: &Path, record: &Installed) -> Option<Refusal> {
    manifest::read_again(untouched(cache, record)?.manifest()).err()
}

/// The package on disk must still be the one approved.
pub fn package(cache: &Path, record: &Installed) -> Option<(Manifest, Package)> {
    as_approved(record, untouched(cache, record)?)
}

/// As `package`, with an error where the disk did not let it be read now, which says nothing of what it holds.
pub fn package_now(cache: &Path, record: &Installed) -> io::Result<Option<(Manifest, Package)>> {
    match read(&cache.join(PACKAGES).join(&record.id)) {
        Ok(package) => Ok(Some(package)
            .filter(|one| one.print() == record.print)
            .and_then(|one| as_approved(record, one))),
        Err(why) => match why.kind() {
            io::ErrorKind::InvalidData | io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => {
                Ok(None)
            }
            _ => Err(why),
        },
    }
}

fn as_approved(record: &Installed, package: Package) -> Option<(Manifest, Package)> {
    let manifest = manifest::read_again(package.manifest()).ok()?;
    (manifest.id == record.id).then_some((manifest, package))
}

/// An installed plugin that may speak here: let in, not stopped, and its package and level still what they say.
pub fn let_in(
    cache: &Path,
    id: &str,
    served: &[(u64, u64)],
    community: bool,
    backs: impl Fn(&Installed, &Package) -> bool,
) -> Option<(Installed, Manifest, Package)> {
    let as_said = |record: &Installed, _: &Manifest, package: &Package| backs(record, package);
    match held(cache, id, served, community, as_said) {
        Hold::Backed(held) => Some(*held),
        Hold::Absent | Hold::Shut => None,
    }
}

pub enum Hold {
    Absent,
    Backed(Box<(Installed, Manifest, Package)>),
    Shut,
}

pub fn held(
    cache: &Path,
    id: &str,
    served: &[(u64, u64)],
    community: bool,
    backed: impl FnOnce(&Installed, &Manifest, &Package) -> bool,
) -> Hold {
    let Some(record) = record(cache, id).filter(|one| one.rules_its_documents(served, community))
    else {
        return Hold::Absent;
    };
    let marks = std::fs::read(cache.join(HEALTH))
        .map(|bytes| Marks::read(&bytes))
        .unwrap_or_default();
    // Its documents stay as closed to agents as when nothing backs it: a plugin gone bad may have written in them.
    if marks.withdrawn(&record).is_some() {
        return Hold::Shut;
    }
    if keeps_shut(cache, &marks, &record) {
        return Hold::Absent;
    }
    match package(cache, &record) {
        Some((manifest, package)) if backed(&record, &manifest, &package) => {
            Hold::Backed(Box::new((record, manifest, package)))
        }
        _ => Hold::Shut,
    }
}

#[cfg(test)]
#[path = "approved_test.rs"]
mod tests;
