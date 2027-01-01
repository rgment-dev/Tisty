//! What a plugin took out of a file of the person's with their yes. The words are the person's, so they are kept here,
//! on this computer alone and past the plugin, until the person puts them back or throws them away.

use std::path::{Path, PathBuf};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::event::Whose;
use crate::linked::{Fault, escapes, on_disk, printed, write_over};
use crate::mirror::Book;
use crate::pieces::{Apart, Back, Kind, Piece, Refused};

const KEPT: u32 = 1;
const ENDING: &str = "json";
const ALONE: &str = "aside.lock";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Aside {
    v: u32,
    pub id: String,
    pub whose: Whose,
    /// The name of its place, as the plugin knows it.
    pub place: String,
    pub root: PathBuf,
    pub at: PathBuf,
    pub piece: Piece,
    /// Its very words, with whatever secret they hold.
    pub said: String,
    pub when: Timestamp,
    was: String,
    after: String,
    /// Whether its file was seen without it, so a file that reads as before does not mean it never went out.
    out: bool,
}

impl Aside {
    /// Its words as they were read in its file with its secrets covered: alone, a line may not say that it is one.
    pub fn covered(&self, shown: impl FnOnce(&str) -> String) -> Option<String> {
        self.piece.covered(&self.was, &shown(&self.was), &self.said)
    }
}

/// Where one is, and who asks for it.
#[derive(Debug, Clone, Copy)]
pub struct From<'a> {
    pub whose: &'a Whose,
    pub place: &'a str,
    pub root: &'a Path,
    pub at: &'a Path,
    pub piece: &'a Piece,
}

/// What the person is asked for: nothing is written yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// The file as it would read.
    pub now: String,
    pub said: String,
    /// Whether it goes back right where it was; a piece that goes out always comes from its place.
    pub there: bool,
    /// The file as it reads now.
    pub was: String,
    seen: Option<String>,
}

impl Asked {
    /// Only its words are lost, and no file is written. They are told as the person may be shown them.
    pub fn lost(says: String) -> Self {
        Self {
            now: String::new(),
            said: says.clone(),
            there: false,
            was: says,
            seen: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    Refused(Refused),
    /// Tisty put it there, or keeps the whole file: that is undone with its mirror.
    Kept,
    /// Its file says it again, so there is nothing to put back and it can be let go.
    Already,
    NotText,
    /// In the cloud and not brought down.
    Away,
    /// The folder is not here.
    NoPlace,
    Missing,
    /// Said by a later Tisty.
    Unread,
    Fault(Fault),
}

impl std::convert::From<Refused> for Why {
    fn from(why: Refused) -> Self {
        Self::Refused(why)
    }
}

impl std::convert::From<Fault> for Why {
    fn from(why: Fault) -> Self {
        Self::Fault(why)
    }
}

/// `shown` covers the secrets of the file as they were covered for the plugin that says those words.
pub fn asked(
    book: &Book,
    from: From<'_>,
    says: &str,
    shown: impl FnOnce(&str) -> String,
) -> Result<Asked, Why> {
    let text = looked(from.root, from.at)?.ok_or(Refused::Gone)?;
    let Apart { now, said } = (from.piece).apart(from.at, &text, &shown(&text), says)?;
    if book.keeps(from.at, &text, &now) {
        return Err(Why::Kept);
    }
    Ok(Asked {
        now,
        said,
        there: true,
        seen: Some(printed(text.as_bytes())),
        was: text,
    })
}

/// Kept before the file is written, so that cut halfway it is never in neither.
pub fn set_aside(
    home: &Path,
    backups: &Path,
    from: From<'_>,
    asked: Asked,
    when: Timestamp,
) -> Result<Aside, Why> {
    let mut one = Aside {
        v: KEPT,
        id: ulid::Ulid::generate().to_string(),
        whose: from.whose.clone(),
        place: from.place.to_owned(),
        root: from.root.to_owned(),
        at: from.at.to_owned(),
        piece: from.piece.clone(),
        said: asked.said,
        when,
        was: asked.was,
        after: asked.now,
        out: false,
    };
    let _alone = alone(home)?;
    keep(home, &one)?;
    let Err(why) = lands(backups, from.root, from.at, &one.after, &asked.seen) else {
        went_out(home, &mut one);
        return Ok(one);
    };
    // Some drives tell a write that landed as failed, and then the only copy is this one.
    match looked(from.root, from.at) {
        Ok(Some(text)) if text == one.after => {
            went_out(home, &mut one);
            Ok(one)
        }
        Ok(Some(text)) if holds(&one, &text) => {
            let _ = forget(home, &one.id);
            Err(why)
        }
        _ => Err(why),
    }
}

/// Whether a file may be looked at now: a look alone starts a Linux that is off.
pub type Awake<'a> = &'a dyn Fn(&Path) -> bool;

/// Every one kept, the oldest first. One that never left its file, cut before it was written, is forgotten.
pub fn all(home: &Path, awake: Awake<'_>) -> Result<Vec<Result<Aside, Why>>, Why> {
    if !home.is_dir() {
        return Ok(Vec::new());
    }
    let _alone = alone(home)?;
    let mut all: Vec<PathBuf> = std::fs::read_dir(home)
        .into_iter()
        .flatten()
        .flatten()
        .map(|one| one.path())
        .filter(|one| one.extension().is_some_and(|ending| ending == ENDING))
        .collect();
    all.sort();
    let all = all
        .into_iter()
        .map(|at| read(&at).map(|one| looked_for(home, one, awake)));
    Ok(all.filter_map(Result::transpose).collect())
}

pub fn one(home: &Path, id: &str, awake: Awake<'_>) -> Result<Aside, Why> {
    let at = named(home, id)?;
    if !home.is_dir() {
        return Err(Why::Missing);
    }
    let _alone = alone(home)?;
    looked_for(home, read(&at)?, awake).ok_or(Why::Missing)
}

/// How its file would read with it again.
pub fn back(book: &Book, one: &Aside) -> Result<Asked, Why> {
    let text = looked(&one.root, &one.at)?;
    let seen = text.as_deref().map(|text| printed(text.as_bytes()));
    let text = text.unwrap_or_default();
    let (now, there) = match (one.piece).back(&one.at, &text, &one.said, (&one.was, &one.after))? {
        Back::Already => {
            // One a mirror put there goes with the mirror, and the person's would go with it.
            let alone = (one.piece).apart(&one.at, &text, &text, &one.said);
            let theirs = alone.is_ok_and(|alone| book.made_there(&one.at, &text, &alone.now));
            return Err(match theirs {
                true => Why::Kept,
                false => Why::Already,
            });
        }
        Back::There(now) => (now, true),
        Back::Elsewhere(now) => (now, false),
    };
    Ok(Asked {
        now,
        said: one.said.clone(),
        there,
        was: text,
        seen,
    })
}

/// Let go only once its file has it.
pub fn put_back(home: &Path, backups: &Path, one: &Aside, asked: &Asked) -> Result<(), Why> {
    let _alone = alone(home)?;
    // Put back from another window meanwhile, it is not put twice.
    let mut kept = read(&named(home, &one.id)?)?;
    // Cut after its file has it, it is known by it.
    kept.out = false;
    keep(home, &kept)?;
    if let Err(why) = lands(backups, &one.root, &one.at, &asked.now, &asked.seen) {
        went_out(home, &mut kept);
        return Err(why);
    }
    forget(home, &one.id)
}

/// When its file says it again, or the person throws it away.
pub fn forget(home: &Path, id: &str) -> Result<(), Why> {
    match std::fs::remove_file(named(home, id)?) {
        Err(why) if why.kind() != std::io::ErrorKind::NotFound => Err(Fault::from(why).into()),
        _ => Ok(()),
    }
}

// Held until the file is written too: looked at in between, one on its way out would read as never gone.
fn alone(home: &Path) -> Result<std::fs::File, Why> {
    std::fs::create_dir_all(home).map_err(Fault::from)?;
    let _ = crate::paths::ours_alone(home);
    let one = std::fs::File::create(home.join(ALONE)).map_err(Fault::from)?;
    one.lock().map_err(Fault::from)?;
    Ok(one)
}

// Whoever asks says the name, and a name is no way to another folder.
fn named(home: &Path, id: &str) -> Result<PathBuf, Why> {
    let plain = !id.is_empty() && id.bytes().all(|one| one.is_ascii_alphanumeric());
    plain
        .then(|| home.join(format!("{id}.{ENDING}")))
        .ok_or(Why::Missing)
}

fn read(at: &Path) -> Result<Aside, Why> {
    let said = match std::fs::read(at) {
        Ok(said) => said,
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Err(Why::Missing),
        Err(why) => return Err(Fault::from(why).into()),
    };
    let one: Aside = serde_json::from_slice(&said).map_err(|_| Why::Unread)?;
    (one.v <= KEPT).then_some(one).ok_or(Why::Unread)
}

fn holds(one: &Aside, text: &str) -> bool {
    let told = (one.piece).back(&one.at, text, &one.said, (&one.was, &one.after));
    told == Ok(Back::Already)
}

fn keep(home: &Path, one: &Aside) -> Result<(), Why> {
    let said = serde_json::to_vec(one).map_err(|why| Fault::Io(why.to_string()))?;
    let into = named(home, &one.id)?;
    crate::store::write_atomic(&into, &said).map_err(Fault::from)?;
    let _ = crate::paths::ours_alone(&into);
    Ok(())
}

fn went_out(home: &Path, one: &mut Aside) {
    one.out = true;
    // Unsaid, whoever looks next says it.
    let _ = keep(home, one);
}

// Cut halfway, its file tells whether it went out.
fn looked_for(home: &Path, mut one: Aside, awake: Awake<'_>) -> Option<Aside> {
    if one.out || !awake(&one.at) {
        return Some(one);
    }
    match looked(&one.root, &one.at) {
        Ok(Some(text)) if text == one.was => {
            let _ = forget(home, &one.id);
            return None;
        }
        Ok(_) => went_out(home, &mut one),
        Err(_) => {}
    }
    Some(one)
}

fn looked(root: &Path, at: &Path) -> Result<Option<String>, Why> {
    if !root.is_dir() {
        return Err(Why::NoPlace);
    }
    if escapes(root, at) {
        return Err(Fault::Linked.into());
    }
    if crate::holes::a_hole(at) {
        return Err(Why::Away);
    }
    let said = on_disk(at)?.map(String::from_utf8).transpose();
    said.map_err(|_| Why::NotText)
}

fn lands(
    backups: &Path,
    root: &Path,
    at: &Path,
    now: &str,
    seen: &Option<String>,
) -> Result<(), Why> {
    if !root.is_dir() {
        return Err(Why::NoPlace);
    }
    if escapes(root, at) {
        return Err(Fault::Linked.into());
    }
    Ok(write_over(backups, at, now.as_bytes(), Some(seen))?)
}

/// Whether the permission it takes is the one for what another program runs, and not the one for what it obeys.
pub fn runs(at: &Path, piece: &Piece) -> bool {
    let ending = at.extension().and_then(|one| one.to_str());
    match piece.kind {
        Kind::Key | Kind::Item => true,
        Kind::Line => ending.is_some_and(|one| one.eq_ignore_ascii_case("txt")),
        Kind::Section => false,
    }
}

#[cfg(test)]
#[path = "aside_test.rs"]
mod tests;
