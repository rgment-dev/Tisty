use std::collections::{BTreeMap, BTreeSet};
use std::io::{Error, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use tisty_plugin::calls::{Ask, Lacks};
use tisty_plugin::targets::{self, Bases};

use crate::platform::{Current, FolderGuard, Guard};

const ASKED: &str = "folders-asked.json";

pub struct Doors {
    guard: Option<Guard>,
    book: PathBuf,
    look: fn(&Path) -> std::io::Result<()>,
    there: fn(&Path) -> bool,
}

#[derive(Default, Serialize, Deserialize)]
struct Asked {
    machine: String,
    folders: BTreeSet<PathBuf>,
}

static WRITING: Mutex<()> = Mutex::new(());

impl Doors {
    pub fn here(private: &Path) -> Self {
        Self {
            guard: Current::GUARD,
            book: private.join(ASKED),
            look: |at| std::fs::read_dir(at).map(|_| ()),
            there: |at| std::fs::symlink_metadata(at).is_ok(),
        }
    }

    pub fn lacking(&self, home: Option<&Path>, at: &Path) -> Option<Lacks> {
        if let Some(lacks) = self.unasked(home, at) {
            return Some(lacks);
        }
        let why = self.peek(home, at).err()?;
        self.refused(home, at, &why)
    }

    pub fn unasked(&self, home: Option<&Path>, at: &Path) -> Option<Lacks> {
        let folder = guarded(self.guard?, home, at)?;
        ((self.there)(&folder) && !self.asked().contains(&folder))
            .then_some(Lacks::system(Ask::Now))
    }

    fn peek(&self, home: Option<&Path>, at: &Path) -> std::io::Result<()> {
        if linked_below(home, at) {
            return Ok(());
        }
        let top = self.guard.and_then(|guard| guarded(guard, home, at));
        let mut here = at;
        loop {
            let said = (self.look)(here);
            let climbs = match said.as_ref().map_err(Error::kind) {
                Err(ErrorKind::NotADirectory) => true,
                Err(ErrorKind::NotFound) => top.is_some(),
                _ => false,
            };
            match here.parent() {
                Some(up) if climbs && top.as_deref() != Some(here) => here = up,
                _ => return said,
            }
        }
    }

    pub fn refused(&self, home: Option<&Path>, at: &Path, why: &Error) -> Option<Lacks> {
        let of_the_person = self.guard.is_some_and(|guard| {
            why.raw_os_error() == Some(guard.refuses_with) && guarded(guard, home, at).is_some()
        });
        match (of_the_person, why.kind()) {
            (true, _) => Some(Lacks::system(Ask::Settings)),
            (false, ErrorKind::PermissionDenied) => Some(Lacks::system(Ask::Never)),
            _ => None,
        }
    }

    pub fn shut(&self, home: Option<&Path>, at: &Path) -> bool {
        !at.is_dir()
            && std::fs::File::open(at).is_err_and(|why| self.refused(home, at, &why).is_some())
    }

    pub fn knock(&self, home: Option<&Path>, places: impl IntoIterator<Item = PathBuf>) {
        let Some(guard) = self.guard else {
            return;
        };
        let mut places: Vec<PathBuf> = places.into_iter().collect();
        let within: Vec<PathBuf> = places
            .iter()
            .flat_map(|at| shelved(guard, home, at))
            .collect();
        places.extend(within);
        for at in places {
            let Some(folder) = guarded(guard, home, &at) else {
                continue;
            };
            let looked = self.peek(home, &at);
            if !looked.is_err_and(|why| why.kind() == ErrorKind::NotFound) {
                self.note(folder);
            }
        }
    }

    fn asked(&self) -> BTreeSet<PathBuf> {
        let here = tisty_core::machine::here().unwrap_or_default();
        std::fs::read(&self.book)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Asked>(&bytes).ok())
            .filter(|asked| asked.machine == here)
            .map(|asked| asked.folders)
            .unwrap_or_default()
    }

    fn note(&self, folder: PathBuf) {
        let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
        let mut folders = self.asked();
        if !folders.insert(folder) {
            return;
        }
        let asked = Asked {
            machine: tisty_core::machine::here().unwrap_or_default(),
            folders,
        };
        let made = self.book.parent().map_or(Ok(()), std::fs::create_dir_all);
        if let (Ok(()), Ok(bytes)) = (made, serde_json::to_vec_pretty(&asked)) {
            let _ = tisty_core::store::write_atomic(&self.book, &bytes);
        }
    }
}

fn guarded(guard: Guard, home: Option<&Path>, at: &Path) -> Option<PathBuf> {
    if let Some((home, rest)) = home.and_then(|home| Some((home, below(home, at)?))) {
        return guard.home.iter().find_map(|one| {
            let names: Vec<&str> = one.split('/').collect();
            let fits = rest.len() >= names.len()
                && names
                    .iter()
                    .zip(&rest)
                    .all(|(name, here)| *name == "*" || name.to_lowercase() == here.to_lowercase());
            fits.then(|| {
                names.iter().zip(&rest).fold(home.to_path_buf(), |at, one| {
                    at.join(if *one.0 == "*" {
                        one.1.as_str()
                    } else {
                        *one.0
                    })
                })
            })
        });
    }
    let drive = below(Path::new(guard.drives), at)?.into_iter().next()?;
    Some(Path::new(guard.drives).join(drive))
}

fn linked_below(home: Option<&Path>, at: &Path) -> bool {
    at.ancestors()
        .take_while(|step| Some(*step) != home)
        .any(|step| std::fs::symlink_metadata(step).is_ok_and(|meta| meta.is_symlink()))
}

fn shelved(guard: Guard, home: Option<&Path>, at: &Path) -> Vec<PathBuf> {
    let shelf = guard
        .home
        .iter()
        .filter_map(|one| Some(home?.join(one.strip_suffix("/*")?)))
        .chain([PathBuf::from(guard.drives)])
        .any(|one| one == at);
    if !shelf {
        return Vec::new();
    }
    let entries = std::fs::read_dir(at).into_iter().flatten().flatten();
    entries
        .filter_map(|one| guarded(guard, home, &one.path()))
        .collect()
}

fn below(root: &Path, at: &Path) -> Option<Vec<String>> {
    at.strip_prefix(root)
        .ok()?
        .components()
        .map(|one| match one {
            Component::Normal(name) => name.to_str().map(str::to_owned),
            _ => None,
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FolderKept {
    pub folder: String,
    pub ask: Option<Ask>,
}

pub fn reached(names: &[String], doors: &Doors, bases: &Bases<'_>) -> Vec<PathBuf> {
    targets::starts(names, bases)
        .into_iter()
        .flat_map(|(_, at)| {
            let within = doors
                .guard
                .map_or_else(Vec::new, |guard| shelved(guard, bases.home, &at));
            match within.is_empty() {
                true => vec![at],
                false => within,
            }
        })
        .collect()
}

pub fn kept(names: &[String], doors: &Doors, bases: &Bases<'_>) -> Vec<FolderKept> {
    let mut all: BTreeMap<PathBuf, Option<Ask>> = BTreeMap::new();
    for at in reached(names, doors, bases) {
        let ask = doors.lacking(bases.home, &at).map(|lacks| lacks.ask);
        let folder = match ask {
            Some(Ask::Never) => None,
            _ => doors
                .guard
                .and_then(|guard| guarded(guard, bases.home, &at)),
        };
        if folder.is_none() && ask.is_none() {
            continue;
        }
        let held = all.entry(folder.unwrap_or(at)).or_default();
        *held = (*held).max(ask);
    }
    all.into_iter()
        .map(|(folder, ask)| FolderKept {
            folder: folder.to_string_lossy().into_owned(),
            ask,
        })
        .collect()
}

pub fn shared_shut(private: &Path, shared: Option<&Path>) -> Option<Lacks> {
    let shared = shared?;
    let why = std::fs::read_dir(shared).err()?;
    let home = tisty_platform::Folders::home(&tisty_platform::Current);
    Doors::here(private).refused(home.as_deref(), shared, &why)
}

#[cfg(test)]
#[path = "os_folders_testing.rs"]
pub mod testing;
#[cfg(test)]
#[path = "os_folders_test.rs"]
mod tests;
