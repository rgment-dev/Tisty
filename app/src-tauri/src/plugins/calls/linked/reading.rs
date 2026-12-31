use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use tisty_core::api::documents::docs::BODY_AT_MOST;
use tisty_core::api::mcp::agent::secret_in;
use tisty_plugin::calls::docs::Body;
use tisty_plugin::calls::linked::{LinkedFile, LinkedList, LinkedText, MOST_FILES};
use tisty_plugin::calls::{Cause, Refused};
use tisty_plugin::targets::{self, Bases};

use crate::plugins::kept::bases::{linked_on_the_way, with_bases_here};
use crate::plugins::kept::os_folders::Doors;
use tisty_plugin::calls::Lacks;

const DEEPEST: usize = 8;

pub fn listed(
    approved: &[String],
    bases: &Bases<'_>,
    doors: &Doors,
    stopped: &dyn Fn() -> bool,
) -> Result<LinkedList, Refused> {
    let mut seen = BTreeMap::new();
    let mut crowded = false;
    let mut barred = Vec::new();
    let mut lacking: Vec<Lacks> = Vec::new();
    for pattern in approved {
        let mut kept_out = Vec::new();
        for (root, start) in targets::starts(std::slice::from_ref(pattern), bases) {
            if stopped() || crowded {
                break;
            }
            if let Some(lacks) = doors.lacking(bases.home, &start) {
                kept_out.push(lacks);
                continue;
            }
            if linked_on_the_way(&root, &start, bases) {
                continue;
            }
            let mut walk = Walk {
                approved,
                bases,
                doors,
                stopped,
                kept_out: Vec::new(),
            };
            crowded = walked(&start, 0, &mut walk, &mut seen);
            kept_out.append(&mut walk.kept_out);
        }
        if !kept_out.is_empty() {
            barred.push(pattern.clone());
            lacking.append(&mut kept_out);
        }
    }
    if let (true, Some(lacks)) = (seen.is_empty(), lacking.iter().min_by_key(|one| one.ask)) {
        return Err(Refused::Lacks(*lacks));
    }
    let mut files: Vec<LinkedFile> = seen
        .into_iter()
        .filter_map(|(at, bytes)| {
            let path = targets::spelled(approved, &at, bases)?;
            Some(LinkedFile { path, bytes })
        })
        .collect();
    files.sort_by(|one, other| one.path.cmp(&other.path));
    files.dedup_by(|one, other| one.path == other.path);
    Ok(LinkedList {
        items: files,
        more: crowded,
        barred,
    })
}

pub fn listed_here(
    approved: &[String],
    private: &Path,
    stopped: &dyn Fn() -> bool,
) -> Result<LinkedList, Refused> {
    let doors = Doors::here(private);
    with_bases_here(|bases| listed(approved, bases, &doors, stopped))
}

struct Walk<'a> {
    approved: &'a [String],
    bases: &'a Bases<'a>,
    doors: &'a Doors,
    stopped: &'a dyn Fn() -> bool,
    kept_out: Vec<Lacks>,
}

impl Walk<'_> {
    fn missed(&mut self, at: &Path, why: &std::io::Error) -> bool {
        self.kept_out
            .extend(self.doors.refused(self.bases.home, at, why));
        false
    }
}

fn walked(at: &Path, depth: usize, walk: &mut Walk<'_>, out: &mut BTreeMap<PathBuf, u64>) -> bool {
    let meta = match std::fs::symlink_metadata(at) {
        Ok(meta) => meta,
        Err(why) => return walk.missed(at, &why),
    };
    if meta.file_type().is_symlink() {
        return false;
    }
    if meta.is_file() {
        if !targets::allows(walk.approved, at, walk.bases) || out.contains_key(at) {
            return false;
        }
        if out.len() >= MOST_FILES {
            return true;
        }
        out.insert(at.to_path_buf(), meta.len());
        return false;
    }
    if !meta.is_dir() || depth >= DEEPEST || !targets::may_hold(walk.approved, at, walk.bases) {
        return false;
    }
    if let Some(lacks) = walk.doors.unasked(walk.bases.home, at) {
        walk.kept_out.push(lacks);
        return false;
    }
    let entries = match std::fs::read_dir(at) {
        Ok(entries) => entries,
        Err(why) => return walk.missed(at, &why),
    };
    let mut entries: Vec<_> = entries.flatten().map(|one| one.path()).collect();
    entries.sort();
    for one in entries {
        if (walk.stopped)() || walked(&one, depth + 1, walk, out) {
            return true;
        }
    }
    false
}

// Judged again on the file as it stands when read, never on what the plugin said or an earlier list.
pub fn read(
    approved: &[String],
    said: &str,
    bases: &Bases<'_>,
    doors: &Doors,
) -> Result<LinkedText, Refused> {
    let (root, at) = targets::unspelled(said, bases).ok_or(Refused::Invalid)?;
    if !targets::allows(approved, &at, bases) {
        return Err(Refused::Unapproved);
    }
    if let Some(lacks) = doors.lacking(bases.home, &at) {
        return Err(Refused::Lacks(lacks));
    }
    if linked_on_the_way(&root, &at, bases) {
        return Err(Refused::For(Cause::Link));
    }
    let missed = |why: std::io::Error| match doors.refused(bases.home, &at, &why) {
        Some(lacks) => Refused::Lacks(lacks),
        None => Refused::Missing,
    };
    let meta = std::fs::symlink_metadata(&at).map_err(missed)?;
    if !meta.is_file() {
        return Err(Refused::Missing);
    }
    if meta.len() > BODY_AT_MOST {
        return Err(Refused::TooBig);
    }
    let bytes = read_unswapped(&root, &at, bases, &missed)?;
    if secret_in(&bytes).is_some() {
        return Err(Refused::For(Cause::Secret));
    }
    let text = String::from_utf8(bytes).map_err(|_| Refused::For(Cause::NotText))?;
    let path = targets::spelled(approved, &at, bases).ok_or(Refused::Unapproved)?;
    Ok(LinkedText {
        path,
        body: Body { text, cut: false },
    })
}

pub fn read_here(approved: &[String], said: &str, private: &Path) -> Result<LinkedText, Refused> {
    let doors = Doors::here(private);
    with_bases_here(|bases| read(approved, said, bases, &doors))
}

// Read through one handle; the path must then still be that plain file, so a link swapped in meanwhile is refused.
fn read_unswapped(
    root: &Path,
    at: &Path,
    bases: &Bases<'_>,
    missed: &dyn Fn(std::io::Error) -> Refused,
) -> Result<Vec<u8>, Refused> {
    let file = std::fs::File::open(at).map_err(missed)?;
    let opened = file.metadata().map_err(|_| Refused::Missing)?;
    let mut bytes = Vec::new();
    file.take(BODY_AT_MOST + 1)
        .read_to_end(&mut bytes)
        .map_err(missed)?;
    if bytes.len() as u64 > BODY_AT_MOST {
        return Err(Refused::TooBig);
    }
    let now = std::fs::symlink_metadata(at).map_err(|_| Refused::Missing)?;
    let same = now.is_file()
        && opened.is_file()
        && now.len() == opened.len()
        && now.modified().ok() == opened.modified().ok();
    if linked_on_the_way(root, at, bases) {
        return Err(Refused::For(Cause::Link));
    }
    same.then_some(bytes).ok_or(Refused::Changed)
}

#[cfg(test)]
#[path = "reading_test.rs"]
mod tests;
