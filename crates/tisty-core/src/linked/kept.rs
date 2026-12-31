use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::Fault;

pub const KEPT_AT_MOST: usize = 20;
// The first backup is the file as it was before Tisty first wrote over it, so the cap never takes it.
const PINNED: u64 = 1;
const SHELVES: &str = "kept";
const WHERE: &str = "where.txt";
const DIGITS: usize = 10;
const FROM: &str = "from";
const NOW: &str = "now.from";
const LOST: &str = "now.lost";
const HIGHEST: &str = "highest.txt";

/// The documents a text came from; `None` when nobody can tell.
pub type Origin = Option<BTreeSet<String>>;

/// What a shelf keeps before the oldest copies go; one somebody named never counts.
#[derive(Debug, Clone, Copy)]
pub struct Cap {
    pub copies: usize,
    pub bytes: u64,
    pub pins_the_first: bool,
}

impl Cap {
    pub const BACKUPS: Self = Self {
        copies: KEPT_AT_MOST,
        bytes: u64::MAX,
        pins_the_first: true,
    };
    pub const ASKED: Self = Self {
        copies: crate::history::named::EACH_AT_MOST,
        bytes: crate::history::named::EACH_WEIGHS_AT_MOST,
        pins_the_first: false,
    };
}

#[derive(Serialize, Deserialize)]
struct Note {
    /// The bytes it speaks of: an older Tisty numbers a copy of its own over a note it knows nothing of.
    #[serde(default)]
    print: String,
    docs: Origin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub n: u64,
    pub bytes: u64,
    pub pinned: bool,
    /// When the copy was kept, from its file; `n` alone orders copies when this is missing.
    pub at: Option<jiff::Timestamp>,
    pub name: Option<String>,
}

// Each file has its shelf under `base`, named by the print of its path.
fn shelf(base: &Path, at: &Path) -> PathBuf {
    let named = crate::attach::printed(at.to_string_lossy().as_bytes());
    base.join(SHELVES).join(&named[..24])
}

// What a file came from is one note whichever way its name is spelled, where the file system folds case.
fn resting(base: &Path, at: &Path) -> PathBuf {
    shelf(base, Path::new(&super::path_key(at)))
}

fn numbered(shelf: &Path) -> Vec<u64> {
    let mut all: Vec<u64> = std::fs::read_dir(shelf)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|one| one.file_name().to_str()?.parse().ok())
        .collect();
    all.sort_unstable();
    all
}

fn note_of(shelf: &Path, n: u64) -> PathBuf {
    shelf.join(format!("{n:0DIGITS$}.{FROM}"))
}

fn noted(at: &Path, print: &str, docs: &Origin) -> Result<(), Fault> {
    let note = Note {
        print: print.to_string(),
        docs: docs.clone(),
        name: None,
    };
    said(at, &note)
}

fn said(at: &Path, note: &Note) -> Result<(), Fault> {
    let said = serde_json::to_vec(note).map_err(|why| Fault::Io(why.to_string()))?;
    crate::store::write_atomic(at, &said)?;
    let _ = crate::paths::ours_alone(at);
    Ok(())
}

/// Says which documents the file as it stands came from; or, when that cannot be written, that nobody can tell, so an
/// older note never speaks for it.
pub fn say_from(base: &Path, at: &Path, docs: &Origin) -> Result<(), Fault> {
    say_anew(base, at, docs).or_else(|why| {
        let lost = resting(base, at).join(LOST);
        crate::store::write_atomic(&lost, b"").map_err(|_| why)
    })
}

/// The same where a note must not stop a write: with none left behind, nobody can tell either.
pub fn say_or_drop(base: &Path, at: &Path, docs: &Origin) -> Result<(), Fault> {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    say_from(base, at, docs).or_else(|why| {
        match std::fs::remove_file(resting(base, at).join(NOW)) {
            Err(e) if !matches!(e.kind(), NotFound | NotADirectory) => Err(why),
            _ => Ok(()),
        }
    })
}

/// The same once what is noted already tells too much: when it fails, that stays.
pub fn say_anew(base: &Path, at: &Path, docs: &Origin) -> Result<(), Fault> {
    let rest = resting(base, at);
    std::fs::create_dir_all(&rest)?;
    let _ = crate::paths::ours_alone(&rest);
    noted(&rest.join(NOW), "", docs)?;
    let _ = std::fs::remove_file(rest.join(LOST));
    Ok(())
}

/// What was last said of the file, or `None` with nothing said. A note lost or unreadable says that nobody can tell.
pub fn said_from(base: &Path, at: &Path) -> Option<Origin> {
    let rest = resting(base, at);
    if rest.join(LOST).exists() {
        return Some(None);
    }
    match std::fs::read(rest.join(NOW)) {
        Ok(said) => Some(serde_json::from_slice(&said).map_or(None, |note: Note| note.docs)),
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => Some(None),
    }
}

/// Which documents a copy that reads `bytes` came from. One kept before copies said so has nobody to tell.
pub fn kept_from(base: &Path, at: &Path, n: u64, bytes: &[u8]) -> Origin {
    let said = std::fs::read(note_of(&shelf(base, at), n)).ok()?;
    let note: Note = serde_json::from_slice(&said).ok()?;
    (note.print == crate::attach::printed(bytes))
        .then_some(note.docs)
        .flatten()
}

// A note whose copy the cap took, or an older Tisty did, speaks of nothing any more.
fn swept(shelf: &Path) {
    for one in std::fs::read_dir(shelf).into_iter().flatten().flatten() {
        let at = one.path();
        let numbers = at.file_stem().is_some_and(|name| {
            name.to_str()
                .is_some_and(|name| name.parse::<u64>().is_ok())
        });
        if numbers
            && at.extension().is_some_and(|ends| ends == FROM)
            && !at.with_extension("").exists()
        {
            let _ = std::fs::remove_file(at);
        }
    }
}

/// Keeps the bytes, and beside them which documents they came from where the caller can say: a copy without a note,
/// or whose note could not be written, has nobody to tell.
pub fn keep(base: &Path, at: &Path, bytes: &[u8], from: Option<&Origin>) -> Result<u64, Fault> {
    keep_within(base, at, bytes, from, Cap::BACKUPS)
}

pub fn keep_within(
    base: &Path,
    at: &Path,
    bytes: &[u8],
    from: Option<&Origin>,
    cap: Cap,
) -> Result<u64, Fault> {
    let shelf = shelf(base, at);
    std::fs::create_dir_all(&shelf)?;
    let _ = crate::paths::ours_alone(&shelf);
    crate::store::write_atomic(&shelf.join(WHERE), at.to_string_lossy().as_bytes())?;
    let was = numbered(&shelf);
    // A write tried again over a locked file would push real backups out of the cap with copies. The same words stay
    // with what was said of them first.
    if let Some(&last) = was.last()
        && std::fs::read(copy_of(&shelf, last)).is_ok_and(|kept| kept == bytes)
    {
        return Ok(last);
    }
    let n = highest(&shelf).max(was.last().copied().unwrap_or_default()) + 1;
    let into = copy_of(&shelf, n);
    crate::store::write_atomic(&into, bytes)?;
    let _ = crate::paths::ours_alone(&into);
    if let Some(docs) = from {
        let _ = noted(&note_of(&shelf, n), &crate::attach::printed(bytes), docs);
    }
    capped(&shelf, n, cap);
    swept(&shelf);
    Ok(n)
}

fn capped(shelf: &Path, newest: u64, cap: Cap) {
    let mut all: Vec<(u64, u64)> = numbered(shelf)
        .into_iter()
        .filter(|n| !(cap.pins_the_first && *n == PINNED) && goes(shelf, *n))
        .filter_map(|n| Some((n, std::fs::metadata(copy_of(shelf, n)).ok()?.len())))
        .collect();
    all.reverse();
    let mut weigh: u64 = all.iter().map(|(_, bytes)| bytes).sum();
    while let Some((old, bytes)) = all.pop() {
        if old == newest || (all.len() < cap.copies && weigh <= cap.bytes) {
            break;
        }
        let _ = std::fs::remove_file(copy_of(shelf, old));
        weigh -= bytes;
    }
}

fn copy_of(shelf: &Path, n: u64) -> PathBuf {
    shelf.join(format!("{n:0DIGITS$}"))
}

// Read against the bytes only when it says a name, so a shelf with none pays nothing.
fn name_of(shelf: &Path, n: u64) -> Option<String> {
    let note: Note = serde_json::from_slice(&std::fs::read(note_of(shelf, n)).ok()?).ok()?;
    let name = note.name?;
    let bytes = std::fs::read(copy_of(shelf, n)).ok()?;
    (note.print == crate::attach::printed(&bytes)).then_some(name)
}

// Only what was read lets a copy go: one whose note or bytes cannot be read may have a name.
pub(super) fn goes(shelf: &Path, n: u64) -> bool {
    let said = match std::fs::read(note_of(shelf, n)) {
        Ok(said) => said,
        Err(why) => return why.kind() == std::io::ErrorKind::NotFound,
    };
    match serde_json::from_slice::<Note>(&said) {
        Ok(note) if note.name.is_none() => true,
        Ok(note) => std::fs::read(copy_of(shelf, n))
            .is_ok_and(|bytes| note.print != crate::attach::printed(&bytes)),
        Err(_) => true,
    }
}

// The highest number a dropped copy had: given again, it would name other bytes to whoever still holds it. One that
// cannot be read never stops a backup.
fn highest(shelf: &Path) -> u64 {
    let said = std::fs::read_to_string(shelf.join(HIGHEST)).unwrap_or_default();
    let said = said.trim().parse().unwrap_or_default();
    match said < 10_u64.pow(DIGITS as u32) {
        true => said,
        false => 0,
    }
}

/// Gives a copy a name, or another: from then on no cap takes it.
pub fn name(base: &Path, at: &Path, n: u64, name: &str) -> Result<(), Fault> {
    let bytes = read_kept(base, at, n)?;
    let docs = kept_from(base, at, n, &bytes);
    let note = Note {
        print: crate::attach::printed(&bytes),
        docs,
        name: Some(name.to_string()),
    };
    said(&note_of(&shelf(base, at), n), &note)
}

pub fn drop_kept(base: &Path, at: &Path, n: u64) -> Result<(), Fault> {
    let shelf = shelf(base, at);
    if n > highest(&shelf) && copy_of(&shelf, n).is_file() {
        crate::store::write_atomic(&shelf.join(HIGHEST), n.to_string().as_bytes())?;
    }
    std::fs::remove_file(copy_of(&shelf, n)).map_err(|_| Fault::NoSuchBackup)?;
    swept(&shelf);
    Ok(())
}

/// Every path with copies under `base`, as each was written when its last one was kept.
pub fn shelved(base: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(base.join(SHELVES))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|one| std::fs::read_to_string(one.path().join(WHERE)).ok())
        .map(PathBuf::from)
        .collect()
}

/// Copies all that is kept of a file to another base, where the same file may be said another way: each with its number,
/// its time, its name and where it came from. Where some is kept already, only what came after it goes. Nothing is taken
/// from here.
pub fn shelved_too((base, at): (&Path, &Path), (into, said): (&Path, &Path)) -> Result<(), Fault> {
    let (from, to) = (shelf(base, at), shelf(into, said));
    let all = numbered(&from);
    if all.is_empty() {
        return Ok(());
    }
    if to.exists() {
        let last = highest(&to).max(numbered(&to).last().copied().unwrap_or_default());
        for n in all.into_iter().filter(|n| *n > last) {
            // The note goes first: with no copy it speaks of nothing, and a copy without it has nobody to tell.
            let note = note_of(&from, n);
            if note.is_file() {
                copied(&note, &note_of(&to, n))?;
            }
            copied(&copy_of(&from, n), &copy_of(&to, n))?;
        }
        return Ok(());
    }
    // Whole or not at all: a shelf cut halfway would pass for all there was.
    let making = to.with_extension("making");
    if making.exists() {
        std::fs::remove_dir_all(&making)?;
    }
    std::fs::create_dir_all(&making)?;
    let _ = crate::paths::ours_alone(&making);
    for one in std::fs::read_dir(&from)? {
        let one = one?;
        if one.metadata()?.is_file() {
            copied(&one.path(), &making.join(one.file_name()))?;
        }
    }
    crate::store::write_atomic(&making.join(WHERE), said.to_string_lossy().as_bytes())?;
    std::fs::rename(&making, &to)?;
    Ok(())
}

// When it was kept is the time of its file, and nowhere else.
fn copied(from: &Path, to: &Path) -> Result<(), Fault> {
    crate::store::write_atomic(to, &std::fs::read(from)?)?;
    let _ = crate::paths::ours_alone(to);
    if let Ok(when) = std::fs::metadata(from)?.modified() {
        let one = std::fs::File::options().write(true).open(to)?;
        one.set_modified(when)?;
    }
    Ok(())
}

pub fn kept(base: &Path, at: &Path) -> Vec<Kept> {
    let shelf = shelf(base, at);
    numbered(&shelf)
        .into_iter()
        .rev()
        .filter_map(|n| {
            let meta = std::fs::metadata(copy_of(&shelf, n)).ok()?;
            let at = meta
                .modified()
                .ok()
                .and_then(|when| jiff::Timestamp::try_from(when).ok());
            Some(Kept {
                name: name_of(&shelf, n),
                n,
                bytes: meta.len(),
                pinned: n == PINNED,
                at,
            })
        })
        .collect()
}

pub fn read_kept(base: &Path, at: &Path, n: u64) -> Result<Vec<u8>, Fault> {
    std::fs::read(copy_of(&shelf(base, at), n)).map_err(|_| Fault::NoSuchBackup)
}
