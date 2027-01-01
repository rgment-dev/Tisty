//! What this computer remembers of each file: what both sides said when they last agreed, and what the person chose.

mod apart;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tisty_platform::{Current, Facts};
use unicode_normalization::UnicodeNormalization;

use super::batch::{held, mended};
use super::union::{named, signed, unsigned};
use super::{Answer, Asking, Finish, Lands, Released, Union, Why};
use crate::event::Whose;
use crate::linked::{Fault, on_disk, path_key, printed};
use crate::model::Hand;
use crate::pieces::{Kind, Left, Piece, Says};

const NOTED: u32 = 1;
const NAME: &str = "book.json";
const TEXTS: &str = "texts";
const ALONE: &str = "book.lock";
const GOING: &str = "going.lock";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    pub at: PathBuf,
    pub doc: String,
    /// Which union and place keep it so, as `signed` says; empty when nobody told.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub from: String,
    /// The print of what the document left in the file, and of what the file held.
    pub said: String,
    pub file: String,
    /// What the file held before each of the last times Tisty wrote it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub before: Vec<String>,
    /// The print of the document's own words, kept whole to join two changes later; empty when they are not.
    pub words: String,
    #[serde(default)]
    pub finish: Finish,
    /// The document came from this file, which is never for Tisty to write nor to take away. `file` is the print of what
    /// it held, and `said` that of the words that came of it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub came: bool,
    /// How many passwords of the file its document has under a mark. While there are some the file only comes in, whatever
    /// becomes of the marks, or what the document says would go over them.
    #[serde(default, skip_serializing_if = "none")]
    pub hid: usize,
    /// Its plugin was given those as they are and its document says them no more, so it is not asked for them again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dropped: bool,
    /// Its plugin turned one into the other, so `said` is the file's and only `words` tells of the document.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shaped: bool,
    /// It was out of its mirror since: what moved on either side clashes, until both are seen as they were or alike.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub apart: bool,
    /// Only this piece of the file is the document's, and the rest is somebody else's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<Parted>,
}

fn none(many: &usize) -> bool {
    *many == 0
}

impl Row {
    /// Whether its file is the person's alone: never for Tisty to write, to take away nor to tell as its own.
    pub fn only_in(&self) -> bool {
        self.came || self.hid > 0
    }

    pub(super) fn of(&self, from: &str, doc: &str) -> bool {
        self.from == from && self.doc == doc
    }

    fn sets_apart(&mut self) {
        match self.part {
            Some(_) => self.said.clear(),
            None => self.apart = true,
        }
    }

    pub fn spot(&self) -> Spot<'_> {
        Spot::of(
            &self.at,
            self.part.as_ref().map(|one| &one.piece),
            &self.doc,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parted {
    pub piece: Piece,
    pub left: Left,
}

/// A whole file, or one piece of it. Each document has an item of its own in a list, and any other piece is of one.
#[derive(Debug, Clone, Copy)]
pub struct Spot<'a> {
    at: &'a Path,
    part: Option<(&'a Piece, &'a str)>,
}

impl<'a> Spot<'a> {
    pub fn of(at: &'a Path, part: Option<&'a Piece>, doc: &'a str) -> Self {
        Self {
            at,
            part: part.map(|one| (one, if one.kind == Kind::Item { doc } else { "" })),
        }
    }

    /// What tells it from any other, by the way to its file as it is spelled.
    pub fn key(&self) -> String {
        self.named(path_key(self.at))
    }

    /// Whatever way the name of its file is spelled.
    pub fn name(&self) -> String {
        self.named(one_name(self.at))
    }

    fn named(&self, at: String) -> String {
        match self.part {
            Some((piece, doc)) => {
                let kind = match piece.kind {
                    Kind::Key => "key",
                    Kind::Line => "line",
                    Kind::Section => "section",
                    Kind::Item => "item",
                };
                [&at, kind, &piece.name(), doc].join("\0")
            }
            None => at,
        }
    }
}

impl<'a, T: AsRef<Path> + ?Sized> From<&'a T> for Spot<'a> {
    fn from(at: &'a T) -> Self {
        let at = at.as_ref();
        Self { at, part: None }
    }
}

/// A file as it was before the first piece Tisty put in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Bare {
    /// The print of its words, kept whole; `None` when there was no file.
    pub was: Option<String>,
    /// Its print when Tisty last wrote it; empty once somebody else did too.
    pub now: String,
}

/// A piece on its way in or out, noted before its file is written: cut right after, Tisty would not know its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Begun {
    pub at: PathBuf,
    /// Which piece.
    pub key: String,
    /// The others of the file that go with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    /// What to remember then; `None` when the piece goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<Row>,
    /// The print the file has once it is done; `None` when the file goes.
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bare: Option<Bare>,
}

/// What stands still on this computer: a whole union, one thing in it, one place of it, or that thing there.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Pause {
    pub mirror: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
}

impl Pause {
    /// Whether what stands still by the other one does by this one too.
    fn covers(&self, other: &Self) -> bool {
        let wide = |mine: &Option<String>, its: &Option<String>| mine.is_none() || mine == its;
        self.mirror == other.mirror
            && wide(&self.doc, &other.doc)
            && wide(&self.place, &other.place)
    }

    /// Whether it stops what `signed` names so.
    pub(super) fn holds(&self, from: &str, doc: &str) -> bool {
        let place = from.strip_prefix(self.mirror.as_str());
        let place = place.and_then(|one| one.strip_prefix('/'));
        place.is_some_and(|there| {
            self.doc.as_deref().is_none_or(|one| one == doc)
                && self.place.as_deref().is_none_or(|one| one == there)
        })
    }
}

/// The person's yes on this computer to a union as it reads, and whose words they let out with it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    pub said: String,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub hands: BTreeSet<Hand>,
    /// Where each of its places led then. To one that leads elsewhere, or was taken away since, nothing goes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub roots: BTreeMap<String, PathBuf>,
    /// Where in Tisty what comes goes, for a union that brings what is not a document yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lands: Option<Lands>,
    /// How much of it waits, where the person chose other than what the union asks for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asking: Option<Asking>,
}

impl Grant {
    /// Whether the person said yes to that place where it is now.
    pub fn reaches(&self, place: &str, root: &Path) -> bool {
        let was = self.roots.get(place);
        was.is_some_and(|was| path_key(was) == path_key(root))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Choice {
    doc: String,
    #[serde(default)]
    over: BTreeSet<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Book {
    v: u32,
    /// The computer it is of. What the person said yes to on one is no yes on another.
    machine: String,
    #[serde(default)]
    rows: BTreeMap<String, Row>,
    #[serde(default)]
    answers: BTreeMap<String, Answer>,
    /// Which document goes to a file that two of them name.
    #[serde(default)]
    chosen: BTreeMap<String, Choice>,
    #[serde(default)]
    paused: BTreeSet<Pause>,
    /// Those a plugin paused, apart: it may let them go on, and never what the person paused.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    aside: BTreeSet<Pause>,
    /// Those the person took out of a mirror on any computer, as the log last said it.
    #[serde(default, skip_serializing_if = "Released::is_empty")]
    released: Released,
    /// The places of each mirror that the person said are not for this computer.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    not_here: BTreeSet<(String, String)>,
    #[serde(default)]
    grants: BTreeMap<String, Grant>,
    /// The unions that began here with a yes the person had given before. It is said once, and stays said.
    #[serde(default)]
    began: BTreeSet<String>,
    /// Files whose words are known no more. They still say that their folder had them, so none left is a disk away.
    #[serde(default)]
    were: BTreeMap<String, PathBuf>,
    /// Which document each of those files was of. One forgotten before this was kept is of nobody known.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    were_of: BTreeMap<String, String>,
    /// How many times what both sides said was forgotten.
    #[serde(default)]
    forgot: u64,
    /// The documents that have been in each place of a union, though their files are known no more.
    #[serde(default)]
    been: BTreeMap<String, BTreeSet<String>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    begun: BTreeMap<String, Begun>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    bare: BTreeMap<String, Bare>,
}

/// A book that is there and cannot be read: begun again, it would forget what the person paused and said no to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    Damaged,
    Newer,
    /// Its files are being gone through right now.
    Busy,
    Io(String),
}

// Held only while the book is read and written again; it goes with the process.
fn alone(home: &Path) -> Result<std::fs::File, Fault> {
    let one = lock(home, ALONE)?;
    one.lock()?;
    Ok(one)
}

/// Whoever goes through the files, until it is dropped.
pub(super) struct Going {
    _alone: std::fs::File,
    /// Files the book on the disk forgot just now, as somebody changed them after a turn that was cut.
    pub left: Vec<PathBuf>,
}

/// Nobody waits for it: the other one may need what this one holds. What was cut halfway goes back first.
pub(super) fn going(home: &Path, here: &str) -> Result<Going, Unread> {
    let one = lock(home, GOING).map_err(|why| Unread::Io(why.to_string()))?;
    match one.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => return Err(Unread::Busy),
        Err(std::fs::TryLockError::Error(why)) => return Err(Unread::Io(why.to_string())),
    }
    let mended = mended(home, here);
    match mended.stuck {
        // Nobody can tell which files are halfway.
        Some(why) if mended.waits.is_empty() => Err(Unread::Io(why.to_string())),
        _ => Ok(Going {
            _alone: one,
            left: mended.left.into_iter().map(|one| one.0).collect(),
        }),
    }
}

fn lock(home: &Path, name: &str) -> Result<std::fs::File, Fault> {
    std::fs::create_dir_all(home)?;
    let _ = crate::paths::ours_alone(home);
    Ok(std::fs::File::create(home.join(name))?)
}

fn text_kept(home: &Path, print: &str, words: &str) -> Result<(), Fault> {
    let texts = home.join(TEXTS);
    let into = texts.join(print);
    if !into.exists() {
        std::fs::create_dir_all(&texts)?;
        crate::store::write_atomic(&into, words.as_bytes())?;
        let _ = crate::paths::ours_alone(&into);
    }
    Ok(())
}

/// Words kept by their print, unless they cannot be told to be the same for sure.
pub(super) fn text_of(home: &Path, print: &str) -> Option<String> {
    if print.is_empty() {
        return None;
    }
    let said = std::fs::read(home.join(TEXTS).join(print)).ok()?;
    (printed(&said) == print)
        .then(|| String::from_utf8(said).ok())
        .flatten()
}

/// Two names some disk takes for one. Windows and macOS fold letters one by one, which is not how a word is put in
/// small letters, and an accent may be written in two ways.
pub(super) fn one_name(at: &Path) -> String {
    let said = path_key(at);
    match Current::NAMES_FOLD_CASE {
        true => said.nfc().map(folded).collect(),
        false => said,
    }
}

/// The same for a name that computers with other systems compare too: any that some of them takes for one is one.
pub(super) fn one_name_anywhere(inside: &str) -> String {
    inside.nfc().map(folded).collect()
}

fn folded(one: char) -> char {
    let only = |mut all: std::vec::IntoIter<char>| match (all.next(), all.next()) {
        (Some(one), None) => Some(one),
        _ => None,
    };
    let up = only(one.to_uppercase().collect::<Vec<_>>().into_iter()).unwrap_or(one);
    only(up.to_lowercase().collect::<Vec<_>>().into_iter()).unwrap_or(one)
}

/// What a book keeps of the person's words. The copies of their own files beside it are theirs, and stay.
pub(crate) fn kept_files(home: &Path) -> [PathBuf; 2] {
    [home.join(NAME), home.join(TEXTS)]
}

impl Book {
    pub fn fresh(here: &str) -> Self {
        Self {
            v: NOTED,
            machine: here.to_owned(),
            ..Self::default()
        }
    }

    pub fn open(home: &Path, here: &str) -> Result<Self, Unread> {
        let said = match std::fs::read(home.join(NAME)) {
            Ok(said) => said,
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::fresh(here));
            }
            Err(why) => return Err(Unread::Io(why.to_string())),
        };
        let whole: serde_json::Value =
            serde_json::from_slice(&said).map_err(|_| Unread::Damaged)?;
        let book: Self = match whole["v"].as_u64() {
            Some(v) if v > u64::from(NOTED) => return Err(Unread::Newer),
            Some(_) => serde_json::from_value(whole).map_err(|_| Unread::Damaged)?,
            None => return Err(Unread::Damaged),
        };
        if book.machine != here {
            crate::witness::warn(
                crate::witness::channel::STORE,
                "the book of mirrored files is of another computer, so this one starts without its yes",
                &[],
            );
            return Ok(Self::fresh(here));
        }
        Ok(book)
    }

    pub fn keep(&self, home: &Path) -> Result<(), Fault> {
        let _alone = alone(home)?;
        self.put(home)?;
        self.swept(home);
        Ok(())
    }

    fn put(&self, home: &Path) -> Result<(), Fault> {
        let said = serde_json::to_vec(self).map_err(|why| Fault::Io(why.to_string()))?;
        Ok(crate::store::write_atomic(&home.join(NAME), &said)?)
    }

    /// What the person says goes in on its own, over whatever the book says by then, so a round under way hears it.
    pub fn change<T>(
        home: &Path,
        here: &str,
        how: impl FnOnce(&mut Self) -> T,
    ) -> Result<T, Unread> {
        let failed = |why: Fault| Unread::Io(why.to_string());
        let _alone = alone(home).map_err(failed)?;
        let mut book = Self::open(home, here)?;
        let told = how(&mut book);
        book.put(home).map_err(failed)?;
        Ok(told)
    }

    /// What the person takes away. With no book there is no yes to take, and one that is damaged gives none.
    pub fn take_back(home: &Path, here: &str, how: impl FnOnce(&mut Self)) -> Result<(), Unread> {
        if !home.join(NAME).exists() {
            return Ok(());
        }
        match Self::change(home, here, how) {
            Err(Unread::Damaged) => Ok(()),
            told => told,
        }
    }

    /// Only what a round moved, over whatever the person said while it went on.
    pub(super) fn settle(&mut self, home: &Path, was: &Self) -> Result<(), Fault> {
        let _alone = alone(home)?;
        let unread = |why| Fault::Io(format!("{why:?}"));
        let mut now = Self::open(home, &self.machine).map_err(unread)?;
        // A backup came back meanwhile: what the round wrote is of documents that are no more.
        if now.forgot != was.forgot {
            for (key, row) in &self.rows {
                now.unsaid(key.clone(), row.clone());
            }
            now.put(home)?;
            *self = now;
            return Ok(());
        }
        for key in was.rows.keys().chain(self.rows.keys()) {
            let one = self.rows.get(key);
            match one {
                _ if one == was.rows.get(key) => {}
                Some(row) => drop(now.rows.insert(key.clone(), row.clone())),
                None => drop(now.rows.remove(key)),
            }
            if one != was.rows.get(key) {
                now.known_again(key);
            }
        }
        for key in was.begun.keys() {
            if !self.begun.contains_key(key) {
                now.begun.remove(key);
            }
        }
        for key in was.bare.keys().chain(self.bare.keys()) {
            match self.bare.get(key) {
                one if one == was.bare.get(key) => {}
                Some(one) => drop(now.bare.insert(key.clone(), one.clone())),
                None => drop(now.bare.remove(key)),
            }
        }
        for (key, said) in &was.answers {
            if !self.answers.contains_key(key) && now.answers.get(key) == Some(said) {
                now.answers.remove(key);
            }
        }
        for (from, docs) in &self.been {
            let had = was.been.get(from);
            let new = docs
                .iter()
                .filter(|doc| !had.is_some_and(|had| had.contains(*doc)));
            let new: Vec<String> = new.cloned().collect();
            // One the person took back meanwhile does not come again.
            if !new.is_empty() {
                now.been.entry(from.clone()).or_default().extend(new);
            }
        }
        now.put(home)?;
        now.swept(home);
        *self = now;
        Ok(())
    }

    pub(super) fn here(&self) -> &str {
        &self.machine
    }

    /// Why a document no longer goes to that file, when the person said so since `was` was read.
    pub(super) fn stopped<'a>(
        &self,
        was: &Self,
        from: &str,
        doc: &str,
        at: impl Into<Spot<'a>>,
    ) -> Option<Why> {
        let at = at.into();
        let place = |mirror: &str| from.strip_prefix(mirror)?.strip_prefix('/');
        let paused = self.pauses().any(|one| one.holds(from, doc));
        let had = was
            .grants
            .iter()
            .find(|(mirror, _)| place(mirror).is_some());
        let taken = had.is_some_and(|(mirror, grant)| self.grants.get(mirror) != Some(grant));
        let (key, name) = (at.key(), at.name());
        let other = self.answers.get(&key) != was.answers.get(&key)
            || self.chosen.get(&name) != was.chosen.get(&name)
            || self.forgot != was.forgot;
        match (paused, taken, other) {
            (true, _, _) => Some(Why::Paused),
            (_, true, _) => Some(Why::Unagreed),
            (_, _, true) => Some(Why::Moving),
            _ => None,
        }
    }

    pub fn row<'a>(&self, at: impl Into<Spot<'a>>) -> Option<&Row> {
        self.rows.get(&at.into().key())
    }

    pub(super) fn kept_by<'a>(&mut self, at: impl Into<Spot<'a>>, from: &str) {
        if let Some(row) = self.rows.get_mut(&at.into().key()) {
            row.from = from.to_owned();
            row.apart = false;
        }
    }

    pub(super) fn came_by(&mut self, from: &str, doc: &str) {
        let docs = self.been.entry(from.to_owned()).or_default();
        docs.insert(doc.to_owned());
    }

    /// The person let this document out by this union here before, wherever it went or though it is in no place yet.
    pub fn let_out(&mut self, mirror: &str, doc: &str) {
        self.came_by(mirror, doc);
    }

    /// Whether it went to any place of that union, or the person let it out.
    pub fn been(&self, mirror: &str, doc: &str) -> bool {
        let of_it = |from: &str| {
            let rest = from.strip_prefix(mirror);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        let mut all = self.been.iter();
        all.any(|(from, docs)| of_it(from) && docs.contains(doc))
    }

    pub fn rows(&self) -> impl Iterator<Item = &Row> {
        self.rows.values()
    }

    /// Every file Tisty is known to have left, though what it said is forgotten.
    pub(super) fn files(&self) -> impl Iterator<Item = &Path> {
        let rows = self.rows.values().filter(|row| !row.only_in());
        let rows = rows.map(|row| row.at.as_path());
        rows.chain(self.were.values().map(PathBuf::as_path))
    }

    /// The other pieces of a file that Tisty keeps.
    pub(super) fn beside<'a>(&'a self, of: &'a Row) -> impl Iterator<Item = &'a Row> {
        let (own, file) = (of.spot().key(), path_key(&of.at));
        self.rows
            .values()
            .filter(move |row| row.part.is_some() && path_key(&row.at) == file)
            .filter(move |row| row.spot().key() != own)
    }

    /// Whether a mirror has the whole of that file, or a piece of its own in it that would not be the same any more.
    pub fn keeps(&self, at: &Path, was: &str, now: &str) -> bool {
        self.holds(at, was, now, |_| true)
    }

    /// The same, but for what a mirror only took note of, which stays there when the mirror goes.
    pub fn made_there(&self, at: &Path, was: &str, now: &str) -> bool {
        self.holds(at, was, now, |left| left.made.is_some())
    }

    fn holds(&self, at: &Path, was: &str, now: &str, counts: fn(&Left) -> bool) -> bool {
        let file = path_key(at);
        // One that only came in is the person's, to change as they like.
        let its = |row: &&Row| !row.only_in() && path_key(&row.at) == file;
        let mut all = self.rows.values().filter(its);
        self.halfway(at)
            || all.any(|row| {
                row.part.as_ref().is_none_or(|part| {
                    let left = &part.left;
                    let says = |text| {
                        let found = part.piece.find(&row.at, text, Some(left), &left.said);
                        found.map(|one| (one.said, one.says))
                    };
                    counts(left) && says(was) != says(now)
                })
            })
    }

    /// Only remembered: the round, or whoever goes through the files, keeps it.
    pub(crate) fn lay(&mut self, row: Row) {
        let key = row.spot().key();
        self.answers.remove(&key);
        self.known_again(&key);
        self.rows.insert(key, row);
    }

    pub(super) fn bare(&self, file: &Path) -> Option<&Bare> {
        self.bare.get(&path_key(file))
    }

    /// Whether a piece of that file was cut halfway and nobody could tell yet how it ended.
    pub(super) fn halfway(&self, file: &Path) -> bool {
        self.begun.contains_key(&path_key(file))
    }

    /// Said on the disk before a piece is put in its file or taken from it. `text` is what the file held.
    pub(super) fn begin(&mut self, home: &Path, one: Begun, text: &str) -> Result<(), Fault> {
        if let Some(was) = one.bare.as_ref().and_then(|bare| bare.was.as_deref())
            && was == printed(text.as_bytes())
        {
            text_kept(home, was, text)?;
        }
        let key = path_key(&one.at);
        let unread = |why| Fault::Io(format!("{why:?}"));
        Self::change(home, &self.machine, |now| {
            now.begun.insert(key.clone(), one.clone())
        })
        .map_err(unread)?;
        self.begun.insert(key, one);
        Ok(())
    }

    /// It ended well.
    pub(super) fn ended(&mut self, home: &Path, file: &Path) {
        if let Some(one) = self.begun.remove(&path_key(file)) {
            self.done(one);
            self.said(home, &path_key(file));
        }
    }

    // Said on the disk at once, or the next piece of that file would be noted over it. Lost, the next round takes it up
    // from what `begin` said.
    pub(super) fn said(&self, home: &Path, file: &str) {
        let _ = Self::change(home, &self.machine, |now| {
            now.begun.remove(file);
            match self.bare.get(file) {
                Some(bare) => drop(now.bare.insert(file.to_owned(), bare.clone())),
                None => drop(now.bare.remove(file)),
            }
            let of_it = |row: &Row| row.part.is_some() && path_key(&row.at) == file;
            now.rows
                .retain(|key, row| !of_it(row) || self.rows.contains_key(key));
            for (key, row) in self.rows.iter().filter(|(_, row)| of_it(row)) {
                match now.forgot == self.forgot {
                    true => drop(now.rows.insert(key.clone(), row.clone())),
                    false => now.unsaid(key.clone(), row.clone()),
                }
            }
        });
    }

    /// Takes up what was cut, by what each file says now. One that cannot be read waits.
    pub(super) fn taken_up(&mut self, home: &Path) {
        for file in self.resumed(&held(home)) {
            self.said(home, &file);
        }
    }

    /// The same, only remembered. Which files it was about. Those of `held` are still to go back to what they were.
    pub(super) fn resumed(&mut self, held: &BTreeSet<String>) -> Vec<String> {
        let mut told = Vec::new();
        for (key, one) in std::mem::take(&mut self.begun) {
            let now = match held.contains(&key) || crate::holes::a_hole(&one.at) {
                true => None,
                false => on_disk(&one.at).ok(),
            };
            let Some(now) = now else {
                self.begun.insert(key, one);
                continue;
            };
            if self.landed(&one, now.as_deref()) {
                self.done(one);
            }
            told.push(key);
        }
        told
    }

    /// The pieces nobody could tell yet whether they are in their file.
    pub(super) fn untold(&self) -> impl Iterator<Item = &Row> {
        let begun = self.begun.values().filter_map(|one| one.row.as_ref());
        begun.filter(|row| self.row(row.spot()).is_none())
    }

    // Somebody may have written elsewhere in the file since, and then the piece itself tells.
    fn landed(&self, one: &Begun, now: Option<&[u8]>) -> bool {
        if now.map(printed) == one.file {
            return true;
        }
        let holds = |row: &Row| {
            let text = now.and_then(|now| std::str::from_utf8(now).ok());
            let (Some(part), Some(text)) = (&row.part, text) else {
                return false;
            };
            let found = (part.piece).find(&row.at, text, Some(&part.left), &part.left.said);
            found.is_ok_and(|found| found.says == Says::AsWords)
        };
        match &one.row {
            Some(row) => holds(row),
            None => {
                let mut keys = std::iter::once(&one.key).chain(&one.also);
                !keys.any(|key| self.rows.get(key).is_some_and(holds))
            }
        }
    }

    pub(super) fn done(&mut self, one: Begun) {
        let file = path_key(&one.at);
        match one.bare {
            Some(bare) => drop(self.bare.insert(file, bare)),
            None => drop(self.bare.remove(&file)),
        }
        match one.row {
            Some(row) => self.lay(row),
            None => {
                for key in std::iter::once(&one.key).chain(&one.also) {
                    self.gone(key);
                }
            }
        }
    }

    /// A piece is there no more, and what was made to hold it is left for the others to undo.
    pub(super) fn gone(&mut self, key: &str) {
        let Some(row) = self.rows.get(key).cloned() else {
            return;
        };
        let beside: Vec<String> = self.beside(&row).map(|row| row.spot().key()).collect();
        self.drop_row(key);
        let Some(was) = &row.part else { return };
        for key in &beside {
            if let Some(part) = self.rows.get_mut(key).and_then(|row| row.part.as_mut()) {
                part.piece.inherits(&mut part.left, &was.piece, &was.left);
            }
        }
        if !beside.iter().any(|key| self.made(key)) {
            self.bare.remove(&path_key(&row.at));
        }
    }

    /// What Tisty put for one is now what it put for the other.
    pub(super) fn handed(&mut self, from: &str, to: &str) {
        let was = self.rows.get(from).and_then(|row| row.part.clone());
        let to = self.rows.get_mut(to).and_then(|row| row.part.as_mut());
        if let (Some(was), Some(to)) = (was, to) {
            to.left = was.left;
        }
        self.drop_row(from);
    }

    fn made(&self, key: &str) -> bool {
        let part = self.rows.get(key).and_then(|row| row.part.as_ref());
        part.is_some_and(|part| part.left.made.is_some())
    }

    fn drop_row(&mut self, key: &str) {
        self.rows.remove(key);
        self.known_again(key);
        self.answers.remove(key);
    }

    // What Tisty left in a file is so whatever the documents say now: without it, it would not know its own.
    fn unsaid(&mut self, key: String, row: Row) {
        match row.part {
            Some(_) => {
                let row = Row {
                    said: String::new(),
                    ..row
                };
                self.rows.insert(key, row);
            }
            None if row.came => {}
            None if row.hid > 0 => {
                let row = Row {
                    said: String::new(),
                    file: String::new(),
                    ..row
                };
                self.rows.insert(key, row);
            }
            None => {
                self.were_of.insert(key.clone(), row.doc);
                self.were.insert(key, row.at);
            }
        }
    }

    fn known_again(&mut self, key: &str) {
        self.were.remove(key);
        self.were_of.remove(key);
    }

    /// Both sides say the same now. The words land on the disk before the book names them.
    pub fn agree(&mut self, home: &Path, row: Row, words: &str) -> Result<(), Fault> {
        text_kept(home, &row.words, words)?;
        // The whole of it is the document's now.
        let file = path_key(&row.at);
        self.rows
            .retain(|_, one| one.part.is_none() || path_key(&one.at) != file);
        self.bare.remove(&file);
        self.lay(row);
        Ok(())
    }

    /// Both sides are known to say the same, by their print alone. Two changes that come later cannot be joined.
    pub fn known(&mut self, at: &Path, doc: &str, from: &str, print: &str, finish: Finish) {
        let row = Row {
            at: at.to_path_buf(),
            doc: doc.to_owned(),
            from: from.to_owned(),
            said: print.to_owned(),
            file: print.to_owned(),
            before: Vec::new(),
            words: String::new(),
            finish,
            came: false,
            hid: 0,
            dropped: false,
            apart: false,
            shaped: false,
            part: None,
        };
        self.came_by(from, doc);
        self.known_again(&path_key(at));
        self.rows.insert(path_key(at), row);
    }

    /// The document as it read when both last said the same, or `None` when that cannot be told for sure.
    pub fn words(&self, home: &Path, at: &Path) -> Option<String> {
        text_of(home, &self.row(at).filter(|row| !row.apart)?.words)
    }

    pub fn forget<'a>(&mut self, at: impl Into<Spot<'a>>) {
        self.drop_row(&at.into().key());
    }

    /// What both sides last said is not true any more, as when a backup takes the documents back. What the person
    /// chose stays.
    pub fn forget_bases(&mut self) {
        for (key, row) in std::mem::take(&mut self.rows) {
            self.unsaid(key, row);
        }
        for row in self.begun.values_mut().filter_map(|one| one.row.as_mut()) {
            row.said.clear();
        }
        self.answers.clear();
        self.forgot += 1;
    }

    pub fn answer<'a>(&mut self, at: impl Into<Spot<'a>>, said: Answer) {
        self.answers.insert(at.into().key(), said);
    }

    /// What was answered of it holds no more, so it is asked again.
    pub fn unanswer<'a>(&mut self, at: impl Into<Spot<'a>>) {
        self.answers.remove(&at.into().key());
    }

    pub fn answered<'a>(&self, at: impl Into<Spot<'a>>) -> Option<&Answer> {
        self.answers.get(&at.into().key())
    }

    /// `over` are the others that went to that file when the person chose.
    pub fn choose<'a, 'b>(
        &mut self,
        at: impl Into<Spot<'b>>,
        doc: &str,
        over: impl IntoIterator<Item = &'a str>,
    ) {
        let over = over.into_iter().filter(|one| *one != doc);
        let choice = Choice {
            doc: doc.to_owned(),
            over: over.map(str::to_owned).collect(),
        };
        self.chosen.insert(at.into().name(), choice);
    }

    /// The one chosen, unless some other goes there now that the person did not see when they chose.
    pub fn chosen<'a, 'b>(
        &self,
        at: impl Into<Spot<'b>>,
        now: impl IntoIterator<Item = &'a str>,
    ) -> Option<&str> {
        let choice = self.chosen.get(&at.into().name())?;
        now.into_iter()
            .all(|one| one == choice.doc || choice.over.contains(one))
            .then_some(choice.doc.as_str())
    }

    /// The yes a person had given to the same before there were unions. Once for each: what they take back later is
    /// never given again, though all else that said so were lost.
    pub fn began(&mut self, mirror: &str, grant: Grant) -> bool {
        let first = self.began.insert(mirror.to_owned());
        // What they answered here since is not undone.
        if first && self.granted(mirror, &grant.said).is_none() {
            self.grants.insert(mirror.to_owned(), grant);
        }
        first
    }

    /// Where a place led when the person gave that yes, once for each: one they took back stays so.
    pub fn began_at(&mut self, mirror: &str, place: &str, root: PathBuf) {
        let Some(grant) = self.grants.get_mut(mirror) else {
            return;
        };
        if self.began.insert(signed(mirror, place)) {
            grant.roots.entry(place.to_owned()).or_insert(root);
        }
    }

    /// A yes from before that counts no more, whole or in one place, whether or not it was ever said here.
    pub fn never_began(&mut self, mirror: &str, place: Option<&str>) {
        let name = place.map_or_else(|| mirror.to_owned(), |one| signed(mirror, one));
        self.began.insert(name);
    }

    /// Whether that yes was said, or could have been, and is no more.
    pub fn is_spent(&self, mirror: &str) -> bool {
        self.began.contains(mirror) && !self.grants.contains_key(mirror)
    }

    pub fn grant(&mut self, mirror: &str, grant: Option<Grant>) {
        match grant {
            Some(grant) => self.grants.insert(mirror.to_owned(), grant),
            None => self.grants.remove(mirror),
        };
    }

    /// Whoever set them is gone, and every yes with it. What `began` stays said, or a yes from before there were unions
    /// would come back on its own.
    pub fn ungrant_all(&mut self, whose: &Whose) {
        let all = named(whose, "");
        self.grants.retain(|mirror, _| !mirror.starts_with(&all));
        for paused in [&mut self.paused, &mut self.aside] {
            paused.retain(|one| !one.mirror.starts_with(&all));
        }
        self.not_here
            .retain(|(mirror, _)| !mirror.starts_with(&all));
        self.been.retain(|from, _| !from.starts_with(&all));
    }

    /// Nobody can tell any more what the person had let these do. Each asks again and every file is as one found there.
    /// What they paused stays so, and a yes they took back is not given again by one from before.
    pub fn asks_anew(&mut self, whose: &Whose) {
        let all = named(whose, "");
        let of_it = |from: &str| from.starts_with(&all);
        for (mirror, grant) in &self.grants {
            if of_it(mirror) {
                self.began.remove(mirror);
                for place in grant.roots.keys() {
                    self.began.remove(&signed(mirror, place));
                }
            }
        }
        self.grants.retain(|mirror, _| !of_it(mirror));
        self.been.retain(|from, _| !of_it(from));
        let begun = self.begun.values_mut().filter_map(|one| one.row.as_mut());
        for row in begun.filter(|row| of_it(&row.from)) {
            row.said.clear();
        }
        self.forgot += 1;
        for (key, row) in std::mem::take(&mut self.rows) {
            match of_it(&row.from) {
                true => {
                    self.answers.remove(&key);
                    self.unsaid(key, row);
                }
                false => drop(self.rows.insert(key, row)),
            }
        }
    }

    /// The person's answer to where a mirror goes on this computer. It counts while no place is chosen.
    pub fn leave_out(&mut self, mirror: &str, place: &str) {
        self.not_here.insert((mirror.to_owned(), place.to_owned()));
    }

    /// The person chooses the place here after all, for every mirror of its plugin.
    pub fn take_in(&mut self, whose: &Whose, place: &str) {
        let all = named(whose, "");
        let of_it = |mirror: &str, there: &str| mirror.starts_with(&all) && there == place;
        self.not_here
            .retain(|(mirror, there)| !of_it(mirror, there));
    }

    pub fn left_out(&self, mirror: &str, place: &str) -> bool {
        let mut all = self.not_here.iter();
        all.any(|(one, there)| one == mirror && there == place)
    }

    /// Why a place holds a mirror, once what the person answered is known.
    pub fn answered_here(&self, mirror: &str, place: &str, why: Why) -> Why {
        match why {
            Why::Unchosen if self.left_out(mirror, place) => Why::NotHere,
            why => why,
        }
    }

    /// Whoever set it keeps it no more, so what they paused of it is paused no more.
    pub fn unpause_aside(&mut self, mirror: &str) {
        self.aside.retain(|one| one.mirror != mirror);
    }

    /// The person took one place away: each union goes on in its others.
    pub fn ungrant_place(&mut self, whose: &Whose, place: &str) {
        let all = named(whose, "");
        let of_it = |from: &str| {
            unsigned(from).is_some_and(|(by, _, there)| by == *whose && there == place)
        };
        for (_, grant) in self
            .grants
            .iter_mut()
            .filter(|(one, _)| one.starts_with(&all))
        {
            grant.roots.remove(place);
        }
        for paused in [&mut self.paused, &mut self.aside] {
            paused.retain(|one| {
                !(one.mirror.starts_with(&all) && one.place.as_deref() == Some(place))
            });
        }
        self.been.retain(|from, _| !of_it(from));
    }

    /// The folder the person chose for what a union brings, whatever it said then.
    pub fn lands_of(&self, mirror: &str) -> Option<Lands> {
        self.grants.get(mirror)?.lands
    }

    /// What the person chose for a union by that name that still holds for this one, whatever it said then: no choice of
    /// theirs lets more pass than they are asked about now.
    pub fn stricter(&self, mirror: &str, union: &Union) -> Option<Asking> {
        self.grants.get(mirror)?.asking?.over(union)
    }

    /// Whatever the person let go unasked in one is asked about again.
    pub fn tighten(&mut self, mirror: &str, union: Option<&Union>) {
        let asking = union.and_then(|union| self.stricter(mirror, union));
        if let Some(grant) = self.grants.get_mut(mirror) {
            grant.hands.clear();
            grant.asking = asking;
        }
    }

    /// The yes to what a union says now: `print` is that of its words.
    pub fn granted(&self, mirror: &str, print: &str) -> Option<&Grant> {
        self.grants.get(mirror).filter(|one| one.said == print)
    }

    fn pauses(&self) -> impl Iterator<Item = &Pause> {
        self.by_person().chain(&self.aside)
    }

    fn by_person(&self) -> impl Iterator<Item = &Pause> {
        self.paused.union(&self.released.out)
    }

    /// What the log says is out of each mirror now. What is out, or was since this was last told, clashes once it is back
    /// if either side moved. Whether it moved anything.
    pub fn releases(&mut self, now: Released) -> bool {
        let again = now.back.difference(&self.released.back);
        let apart: Vec<&Pause> = now.out.iter().chain(again.map(|(one, _)| one)).collect();
        let mut moved = now != self.released;
        for (key, row) in &mut self.rows {
            if !apart.iter().any(|one| one.holds(&row.from, &row.doc)) {
                continue;
            }
            let was = row.clone();
            row.sets_apart();
            moved |= self.answers.remove(key).is_some() || was != *row;
        }
        self.released = now;
        moved
    }

    /// Whether the person took that document out of that place of a mirror.
    pub(super) fn is_released(&self, from: &str, doc: &str) -> bool {
        self.released.out.iter().any(|one| one.holds(from, doc))
    }

    /// The person's word, over what a plugin said of the very same. Any other pause of a part of it, or of more, stays.
    pub fn pause(&mut self, what: Pause, on: bool) {
        self.aside.remove(&what);
        match on {
            true => self.paused.insert(what),
            false => self.paused.remove(&what),
        };
    }

    pub fn pause_aside(&mut self, what: Pause, on: bool) {
        match on {
            true => self.aside.insert(what),
            false => self.aside.remove(&what),
        };
    }

    /// Whether it stands still because the person said so, of it or of all it is in.
    pub fn paused_by_person(&self, what: &Pause) -> bool {
        self.by_person().any(|one| one.covers(what))
    }

    /// Each pause of a mirror, and whether it is the person's.
    pub fn pauses_of(&self, mirror: &str) -> impl Iterator<Item = (&Pause, bool)> {
        let theirs = self.by_person().map(|one| (one, true));
        let its = self.aside.iter().map(|one| (one, false));
        theirs
            .chain(its)
            .filter(move |(one, _)| one.mirror == mirror)
    }

    /// Whether all of it stands still.
    pub fn stands_still(&self, what: &Pause) -> bool {
        self.pauses().any(|one| one.covers(what))
    }

    pub fn paused(&self, mirror: &str, doc: &str, place: &str) -> bool {
        self.pauses().any(|one| {
            one.mirror == mirror
                && one.doc.as_deref().is_none_or(|one| one == doc)
                && one.place.as_deref().is_none_or(|one| one == place)
        })
    }

    // Only once the book is down: a text it still named on the disk is a base nobody could join from.
    fn swept(&self, home: &Path) {
        let begun = self.begun.values().filter_map(|one| one.bare.as_ref());
        let bare = self.bare.values().chain(begun);
        let named: BTreeSet<&str> = (self.rows.values().map(|row| row.words.as_str()))
            .chain(bare.filter_map(|one| one.was.as_deref()))
            .collect();
        for one in std::fs::read_dir(home.join(TEXTS))
            .into_iter()
            .flatten()
            .flatten()
        {
            if one
                .file_name()
                .to_str()
                .is_some_and(|name| !named.contains(name))
            {
                let _ = std::fs::remove_file(one.path());
            }
        }
    }
}

#[cfg(test)]
#[path = "book_test.rs"]
mod tests;
