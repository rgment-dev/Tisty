//! Several files written all or none, also when the computer goes off halfway.

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tisty_platform::FolderMark;

use super::Book;
use crate::linked::{
    Fault, emptied_up, escapes, on_disk, path_key, printed, remove, said_from, write_from,
    write_over,
};
use crate::paths::folder_mark;

const NOTED: u32 = 1;
const TURN: &str = "turn-";
const NOTE: &str = "note.json";
const SETTLED: &str = ".settled";
const ALONE: &str = "turns.lock";
const NOT_HERE: &str = "its folder is not here";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub root: PathBuf,
    pub at: PathBuf,
    /// The print the file was looked at with; `None` when it was not there.
    pub seen: Option<String>,
    /// `None` takes the file away.
    pub will: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stopped {
    pub at: PathBuf,
    pub why: Fault,
    /// Files written before it stopped that could not go back yet; the next `mended` tries again.
    pub left: bool,
}

/// A file somebody changed after a turn that was cut, so it stays as they left it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Left(pub PathBuf);

#[derive(Debug, Serialize, Deserialize)]
struct Noted {
    v: u32,
    steps: Vec<Was>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Was {
    root: PathBuf,
    at: PathBuf,
    was: Option<String>,
    will: Option<String>,
    /// Where its disk begins, when that is further in than `root`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    disk: Option<PathBuf>,
    /// What told that folder apart; `None` when the system cannot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mark: Option<String>,
    /// When it was made; `None` when its disk does not say, or in a note of an earlier Tisty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    born: Option<u64>,
}

impl Was {
    fn told(&self) -> Option<FolderMark> {
        Some(FolderMark {
            mark: self.mark.clone()?,
            born: self.born,
        })
    }

    fn folder(&self) -> &Path {
        self.disk.as_deref().unwrap_or(&self.root)
    }
}

/// What a folder is known by, or `None` when the system cannot tell.
type Marks = fn(&Path) -> Option<FolderMark>;

/// What became of the turns that were cut.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Mended {
    /// The book forgot what was agreed of each, so the file waits for the person as one Tisty never wrote.
    pub left: Vec<Left>,
    /// The files still halfway, which nobody may write until they go back. With `stuck` and none here, nobody can tell.
    pub waits: Vec<PathBuf>,
    /// Why one is still halfway: its folder is not here, or a newer Tisty began it.
    pub stuck: Option<Fault>,
}

struct Turn {
    home: PathBuf,
    folder: PathBuf,
    note: std::fs::File,
    steps: Vec<Was>,
    marks: Marks,
}

/// Every file is looked at before the first is written, and what each held is on the disk before that too.
pub fn land(home: &Path, steps: &[Step]) -> Result<(), Stopped> {
    land_while(home, steps, &|_| Ok(()))
}

/// The same, asking `lets` for each step by its place right before it is taken.
pub(super) fn land_while(
    home: &Path,
    steps: &[Step],
    lets: &dyn Fn(usize) -> Result<(), Fault>,
) -> Result<(), Stopped> {
    land_by(home, steps, lets, folder_mark)
}

fn land_by(
    home: &Path,
    steps: &[Step],
    lets: &dyn Fn(usize) -> Result<(), Fault>,
    marks: Marks,
) -> Result<(), Stopped> {
    let stopped = |at: &Path, why: Fault| Stopped {
        at: at.to_path_buf(),
        why,
        left: false,
    };
    for step in steps {
        looked(step).map_err(|why| stopped(&step.at, why))?;
    }
    let Some(first) = steps.first() else {
        return Ok(());
    };
    let _alone = alone(home).map_err(|why| stopped(&first.at, why))?;
    if let Some(at) = halfway(home, steps) {
        return Err(stopped(
            &at,
            Fault::Io("a turn cut before still waits for it".into()),
        ));
    }
    let turn = Turn::begun(home, steps, marks).map_err(|why| stopped(&first.at, why))?;
    for (n, step) in steps.iter().enumerate() {
        crate::cache::seam("mirror batch");
        if let Err(why) = lets(n)
            .and_then(|()| turn.stands(n))
            .and_then(|()| written(home, step))
        {
            // From this one on nothing was written, so nothing there has to go back, nor when it is mended later.
            (n..steps.len()).for_each(|n| turn.settles(n));
            let left = turn.undone(None, &mut |_| Ok(())).is_err();
            return Err(Stopped {
                at: step.at.clone(),
                why,
                left,
            });
        }
    }
    crate::cache::seam("mirror batch");
    turn.done();
    Ok(())
}

// Held while a turn lasts, so nobody undoes what is only on its way; it goes with the process.
fn alone(home: &Path) -> Result<std::fs::File, Fault> {
    std::fs::create_dir_all(home)?;
    let _ = crate::paths::ours_alone(home);
    let one = std::fs::File::create(home.join(ALONE))?;
    one.lock()?;
    Ok(one)
}

// A file an earlier turn has yet to put back. Written now, that turn would undo it later.
fn halfway(home: &Path, steps: &[Step]) -> Option<PathBuf> {
    let held = held(home);
    let mut named = steps.iter().map(|one| &one.at);
    named.find(|at| held.contains(&path_key(at))).cloned()
}

/// The files some turn has yet to put back, told by `path_key`.
pub(super) fn held(home: &Path) -> BTreeSet<String> {
    waiting(home).iter().map(|at| path_key(at)).collect()
}

/// Every file some turn has yet to put back, also of one a later Tisty began.
fn waiting(home: &Path) -> Vec<PathBuf> {
    let turns = std::fs::read_dir(home).into_iter().flatten().flatten();
    turns
        .filter(|one| one.file_name().to_string_lossy().starts_with(TURN))
        .filter_map(|one| {
            let said = std::fs::read(one.path().join(NOTE)).ok()?;
            Some((one.path(), serde_json::from_slice::<Files>(&said).ok()?))
        })
        .flat_map(|(folder, noted)| {
            let still = noted.steps.into_iter().enumerate();
            let still = still.filter(move |(n, _)| !settled(&folder, *n));
            still.map(|(_, one)| one.at).collect::<Vec<_>>()
        })
        .collect()
}

/// Which files a turn is of, whatever else a newer Tisty says of it.
#[derive(Deserialize)]
struct Files {
    steps: Vec<File>,
}

#[derive(Deserialize)]
struct File {
    at: PathBuf,
}

fn settled(folder: &Path, n: usize) -> bool {
    folder.join(format!("{n}{SETTLED}")).exists()
}

fn looked(step: &Step) -> Result<Option<Vec<u8>>, Fault> {
    if escapes(&step.root, &step.at) {
        return Err(Fault::Linked);
    }
    if !step.root.is_dir() {
        return Err(Fault::Io(NOT_HERE.into()));
    }
    if crate::holes::a_hole(&step.at) {
        return Err(Fault::Io("it is in the cloud and not here".into()));
    }
    let now = on_disk(&step.at)?;
    match now.as_deref().map(printed) == step.seen {
        true => Ok(now),
        false => Err(Fault::Changed),
    }
}

fn written(home: &Path, step: &Step) -> Result<(), Fault> {
    looked(step)?;
    match &step.will {
        // The copy it leaves says which documents what it covers came from.
        Some(will) if step.seen.is_some() => {
            let docs = said_from(home, &step.at).flatten();
            write_from(home, &step.at, will, Some(&step.seen), &docs)
        }
        Some(will) => write_over(home, &step.at, will, Some(&step.seen)),
        None => {
            let mut nobodys = crate::linked::Written::default();
            remove(home, &mut nobodys, &step.root, &step.at, Some(&step.seen)).map(|_| ())
        }
    }
}

impl Turn {
    fn begun(home: &Path, steps: &[Step], marks: Marks) -> Result<Self, Fault> {
        let folder = home.join(format!("{TURN}{}", ulid::Ulid::generate()));
        std::fs::create_dir_all(&folder)?;
        let _ = crate::paths::ours_alone(&folder);
        let mut note = std::fs::File::create(folder.join(NOTE))?;
        let told = Self::told(&folder, &mut note, steps, marks);
        let steps = told.inspect_err(|_| {
            let _ = std::fs::remove_dir_all(&folder);
        })?;
        names_landed(&folder);
        names_landed(home);
        Ok(Self {
            home: home.to_path_buf(),
            folder,
            note,
            steps,
            marks,
        })
    }

    fn told(
        folder: &Path,
        note: &mut std::fs::File,
        steps: &[Step],
        marks: Marks,
    ) -> Result<Vec<Was>, Fault> {
        let mut all = Vec::with_capacity(steps.len());
        for (n, step) in steps.iter().enumerate() {
            if let Some(was) = looked(step)? {
                let mut kept = std::fs::File::create(folder.join(n.to_string()))?;
                kept.write_all(&was)?;
                crate::counting::flushed(&kept)?;
                // Whoever could run it can once it is back. One nobody may write could not be swept later.
                let may = std::fs::metadata(&step.at).map(|told| told.permissions());
                if let Some(may) = may.ok().filter(|may| !may.readonly()) {
                    let _ = kept.set_permissions(may);
                }
            }
            let disk = begins(&step.root, &step.at, marks);
            let known = marks(&disk);
            all.push(Was {
                born: known.as_ref().and_then(|one| one.born),
                mark: known.map(|one| one.mark),
                disk: Some(disk).filter(|disk| *disk != step.root),
                root: step.root.clone(),
                at: step.at.clone(),
                was: step.seen.clone(),
                will: step.will.as_deref().map(printed),
            });
        }
        let noted = Noted {
            v: NOTED,
            steps: all,
        };
        let said = serde_json::to_vec(&noted).map_err(|why| Fault::Io(why.to_string()))?;
        note.write_all(&said)?;
        crate::counting::flushed(note)?;
        Ok(noted.steps)
    }

    fn done(self) {
        let _ = self.note.set_len(0);
        let _ = crate::counting::flushed(&self.note);
        drop(self.note);
        let _ = std::fs::remove_dir_all(&self.folder);
    }

    /// `left` is told of each file changed since, before the turn lets go of it: not heard, it is told again.
    /// `book` is what was known before a cut, and `None` while the call that took the files goes on.
    fn undone(
        self,
        book: Option<&Book>,
        left: &mut dyn FnMut(&Path) -> Result<(), Fault>,
    ) -> Result<(), Fault> {
        let mut stuck = None;
        for (n, one) in self.steps.iter().enumerate().rev() {
            if settled(&self.folder, n) {
                continue;
            }
            let back = self.back(n, one, book);
            let heard = back.and_then(|back| if back { Ok(()) } else { left(&one.at) });
            if let Err(why) = heard {
                stuck = Some(why);
                continue;
            }
            // What becomes of this file from now on is no business of this turn, though the others still wait.
            self.settles(n);
        }
        // The note stays for the one that could not go back.
        if let Some(why) = stuck {
            return Err(why);
        }
        self.done();
        Ok(())
    }

    fn settles(&self, n: usize) {
        let _ = std::fs::File::create(self.folder.join(format!("{n}{SETTLED}")));
    }

    /// Whether the folder of a step is the one it was when the turn began, or `None` when the system cannot tell.
    fn same(&self, one: &Was) -> Option<bool> {
        Some(one.told()?.is(&(self.marks)(one.folder())?))
    }

    fn stands(&self, n: usize) -> Result<(), Fault> {
        let one = &self.steps[n];
        let same = || self.same(one) != Some(false) || self.known_in(one.folder(), None);
        match one.folder().is_dir() && same() {
            true => Ok(()),
            false => Err(Fault::Io(NOT_HERE.into())),
        }
    }

    // After a restart, or in a cloud drive, the same folder may go by another mark, so what is in it tells.
    fn is_its_own(&self, one: &Was, book: Option<&Book>) -> bool {
        self.same(one) == Some(true) || self.known_in(one.folder(), book)
    }

    // One the turn made tells nothing: it may have been made in the empty folder a disk left.
    fn known_in(&self, folder: &Path, book: Option<&Book>) -> bool {
        let (had, made): (Vec<&Was>, Vec<&Was>) =
            self.steps.iter().partition(|one| one.was.is_some());
        let made: BTreeSet<String> = made.iter().map(|one| path_key(&one.at)).collect();
        let known = book.into_iter().flat_map(Book::files);
        had.iter()
            .map(|one| one.at.as_path())
            .chain(known.filter(|at| !made.contains(&path_key(at))))
            .any(|at| at.starts_with(folder) && at.exists())
    }

    // Whether the file reads now as before the turn. Asked again after a cut, it goes on from where it was.
    fn back(&self, n: usize, one: &Was, book: Option<&Book>) -> Result<bool, Fault> {
        if !one.folder().is_dir() {
            return Err(Fault::Io(NOT_HERE.into()));
        }
        let out = escapes(&one.root, &one.at);
        let now = match out {
            true => None,
            false => on_disk(&one.at)?.as_deref().map(printed),
        };
        // What the turn made is where it made it, so from there it may go.
        let made = one.was.is_none() && now.is_some() && now == one.will;
        if !made && !self.is_its_own(one, book) {
            return Err(Fault::Io(NOT_HERE.into()));
        }
        if out {
            return Ok(false);
        }
        if now == one.was {
            return Ok(true);
        }
        if now != one.will {
            return Ok(false);
        }
        match &one.was {
            Some(print) => {
                let copy = self.folder.join(n.to_string());
                let kept = std::fs::read(&copy)?;
                if printed(&kept) != *print {
                    return Err(Fault::Io("what the file held was not kept whole".into()));
                }
                write_over(&self.home, &one.at, &kept, Some(&now))?;
                if now.is_none()
                    && let Ok(told) = std::fs::metadata(&copy)
                {
                    let _ = std::fs::set_permissions(&one.at, told.permissions());
                }
            }
            None => {
                std::fs::remove_file(&one.at)?;
                emptied_up(&one.root, &one.at);
            }
        }
        Ok(true)
    }
}

/// The folder where the disk `at` is on begins, or `root` when that one is on it too.
fn begins(root: &Path, at: &Path, marks: Marks) -> PathBuf {
    let volume = |one: &Path| marks(one).map(|mark| mark.volume().to_owned());
    let inside = at.ancestors().skip(1).take_while(|up| up.starts_with(root));
    let mut there = inside.skip_while(|up| !up.is_dir());
    let Some(mut folder) = there.next() else {
        return root.to_path_buf();
    };
    let on = volume(folder);
    for up in there.take_while(|up| volume(up) == on) {
        folder = up;
    }
    folder.to_path_buf()
}

// A power cut may keep a file and lose its name. Windows opens no folder as a file, and keeps the order.
fn names_landed(folder: &Path) {
    if let Ok(folder) = std::fs::File::open(folder) {
        let _ = crate::counting::flushed(&folder);
    }
}

/// Undoes every turn cut halfway, but for the files changed since. One whose folder is not here waits for it,
/// and so does one whose folder cannot be told to be the same and has nothing left that was known in it. `here` is this
/// computer, as the book names it.
pub fn mended(home: &Path, here: &str) -> Mended {
    mended_by(home, here, folder_mark)
}

fn mended_by(home: &Path, here: &str, marks: Marks) -> Mended {
    let mut told = Mended::default();
    if !home.is_dir() {
        return told;
    }
    let _alone = match alone(home) {
        Ok(alone) => alone,
        Err(why) => {
            told.stuck = Some(why);
            return told;
        }
    };
    let mut left = Vec::new();
    // Undone in part, what the file says now is what nobody agreed on, and going by it would take it for an edit.
    let mut forgotten = |at: &Path| {
        let forgot = Book::change(home, here, |book| book.forget(at));
        forgot.map_err(|why| Fault::Io(format!("{why:?}")))?;
        left.push(Left(at.to_path_buf()));
        Ok(())
    };
    for one in std::fs::read_dir(home).into_iter().flatten().flatten() {
        if !one.file_name().to_string_lossy().starts_with(TURN) {
            continue;
        }
        match cut(home, &one.path(), marks) {
            Ok(Some(turn)) => {
                let book = Book::open(home, here).unwrap_or_else(|_| Book::fresh(here));
                if let Err(why) = turn.undone(Some(&book), &mut forgotten) {
                    told.stuck = Some(why);
                }
            }
            Ok(None) => {}
            Err(why) => told.stuck = Some(why),
        }
    }
    told.left = left;
    told.waits = waiting(home);
    told
}

fn cut(home: &Path, folder: &Path, marks: Marks) -> Result<Option<Turn>, Fault> {
    let note = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(folder.join(NOTE));
    let mut note = match note {
        // Cut before it was even begun, or while it was being swept.
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => {
            let _ = std::fs::remove_dir_all(folder);
            return Ok(None);
        }
        note => note?,
    };
    let mut said = Vec::new();
    note.read_to_end(&mut said)?;
    // Written whole before any file is, so an empty or torn one means that none was, or that all were.
    let Ok(noted) = serde_json::from_slice::<serde_json::Value>(&said) else {
        drop(note);
        let _ = std::fs::remove_dir_all(folder);
        return Ok(None);
    };
    if noted["v"].as_u64() > Some(u64::from(NOTED)) {
        return Err(Fault::Io("a newer Tisty began it".into()));
    }
    let noted: Noted = serde_json::from_value(noted).map_err(|why| Fault::Io(why.to_string()))?;
    Ok(Some(Turn {
        home: home.to_path_buf(),
        folder: folder.to_path_buf(),
        note,
        steps: noted.steps,
        marks,
    }))
}

#[cfg(test)]
#[path = "batch_test.rs"]
mod tests;
