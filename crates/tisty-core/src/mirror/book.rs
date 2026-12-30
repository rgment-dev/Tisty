//! What this computer remembers of each file: what both sides said when they last agreed, and what the person chose.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tisty_platform::{Current, Facts};
use unicode_normalization::UnicodeNormalization;

use super::{Answer, Finish, Why};
use crate::linked::{Fault, path_key, printed};
use crate::model::Hand;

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
    #[serde(default)]
    grants: BTreeMap<String, Grant>,
    /// The unions that began here with a yes the person had given before. It is said once, and stays said.
    #[serde(default)]
    began: BTreeSet<String>,
    /// Files whose words are known no more. They still say that their folder had them, so none left is a disk away.
    #[serde(default)]
    were: BTreeMap<String, PathBuf>,
    /// How many times what both sides said was forgotten.
    #[serde(default)]
    forgot: u64,
    /// The documents that have been in each place of a union, though their files are known no more.
    #[serde(default)]
    been: BTreeMap<String, BTreeSet<String>>,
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

/// Held by whoever goes through the files. Nobody waits for it: the other one may need what this one holds.
pub(super) fn going(home: &Path) -> Result<std::fs::File, Unread> {
    let one = lock(home, GOING).map_err(|why| Unread::Io(why.to_string()))?;
    match one.try_lock() {
        Ok(()) => Ok(one),
        Err(std::fs::TryLockError::WouldBlock) => Err(Unread::Busy),
        Err(std::fs::TryLockError::Error(why)) => Err(Unread::Io(why.to_string())),
    }
}

fn lock(home: &Path, name: &str) -> Result<std::fs::File, Fault> {
    std::fs::create_dir_all(home)?;
    let _ = crate::paths::ours_alone(home);
    Ok(std::fs::File::create(home.join(name))?)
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

    /// Only what a round moved, over whatever the person said while it went on.
    pub(super) fn settle(&mut self, home: &Path, was: &Self) -> Result<(), Fault> {
        let _alone = alone(home)?;
        let unread = |why| Fault::Io(format!("{why:?}"));
        let mut now = Self::open(home, &self.machine).map_err(unread)?;
        // A backup came back meanwhile: what the round wrote is of documents that are no more.
        if now.forgot != was.forgot {
            let files = self
                .rows
                .iter()
                .map(|(key, row)| (key.clone(), row.at.clone()));
            now.were.extend(files);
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
                now.were.remove(key);
            }
        }
        for (key, said) in &was.answers {
            if !self.answers.contains_key(key) && now.answers.get(key) == Some(said) {
                now.answers.remove(key);
            }
        }
        for (from, docs) in &self.been {
            let been = now.been.entry(from.clone()).or_default();
            been.extend(docs.iter().cloned());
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
    pub(super) fn stopped(&self, was: &Self, from: &str, doc: &str, at: &Path) -> Option<Why> {
        let place = |mirror: &str| from.strip_prefix(mirror)?.strip_prefix('/');
        let paused = self.paused.iter().any(|one| one.holds(from, doc));
        let had = was
            .grants
            .iter()
            .find(|(mirror, _)| place(mirror).is_some());
        let taken = had.is_some_and(|(mirror, grant)| self.grants.get(mirror) != Some(grant));
        let (key, name) = (path_key(at), one_name(at));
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

    pub fn row(&self, at: &Path) -> Option<&Row> {
        self.rows.get(&path_key(at))
    }

    pub(super) fn kept_by(&mut self, at: &Path, from: &str) {
        if let Some(row) = self.rows.get_mut(&path_key(at)) {
            row.from = from.to_owned();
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

    /// Every file known to have been there, though what it said is forgotten.
    pub(super) fn files(&self) -> impl Iterator<Item = &Path> {
        let rows = self.rows.values().map(|row| row.at.as_path());
        rows.chain(self.were.values().map(PathBuf::as_path))
    }

    /// Both sides say the same now. The words land on the disk before the book names them.
    pub fn agree(&mut self, home: &Path, row: Row, words: &str) -> Result<(), Fault> {
        let texts = home.join(TEXTS);
        let into = texts.join(&row.words);
        if !into.exists() {
            std::fs::create_dir_all(&texts)?;
            crate::store::write_atomic(&into, words.as_bytes())?;
            let _ = crate::paths::ours_alone(&into);
        }
        let key = path_key(&row.at);
        self.answers.remove(&key);
        self.were.remove(&key);
        self.rows.insert(key, row);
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
        };
        self.came_by(from, doc);
        self.were.remove(&path_key(at));
        self.rows.insert(path_key(at), row);
    }

    /// The document as it read when both last said the same, or `None` when that cannot be told for sure.
    pub fn words(&self, home: &Path, at: &Path) -> Option<String> {
        let print = Some(&self.row(at)?.words).filter(|print| !print.is_empty())?;
        let said = std::fs::read(home.join(TEXTS).join(print)).ok()?;
        (printed(&said) == *print)
            .then(|| String::from_utf8(said).ok())
            .flatten()
    }

    pub fn forget(&mut self, at: &Path) {
        let key = path_key(at);
        self.rows.remove(&key);
        self.were.remove(&key);
        self.answers.remove(&key);
    }

    /// What both sides last said is not true any more, as when a backup takes the documents back. What the person
    /// chose stays.
    pub fn forget_bases(&mut self) {
        let rows = std::mem::take(&mut self.rows).into_iter();
        self.were.extend(rows.map(|(key, row)| (key, row.at)));
        self.answers.clear();
        self.forgot += 1;
    }

    pub fn answer(&mut self, at: &Path, said: Answer) {
        self.answers.insert(path_key(at), said);
    }

    pub fn answered(&self, at: &Path) -> Option<&Answer> {
        self.answers.get(&path_key(at))
    }

    /// `over` are the others that went to that file when the person chose.
    pub fn choose<'a>(&mut self, at: &Path, doc: &str, over: impl IntoIterator<Item = &'a str>) {
        let over = over.into_iter().filter(|one| *one != doc);
        let choice = Choice {
            doc: doc.to_owned(),
            over: over.map(str::to_owned).collect(),
        };
        self.chosen.insert(one_name(at), choice);
    }

    /// The one chosen, unless some other goes there now that the person did not see when they chose.
    pub fn chosen<'a>(&self, at: &Path, now: impl IntoIterator<Item = &'a str>) -> Option<&str> {
        let choice = self.chosen.get(&one_name(at))?;
        now.into_iter()
            .all(|one| one == choice.doc || choice.over.contains(one))
            .then_some(choice.doc.as_str())
    }

    /// The yes a person had given to the same before there were unions. Once for each: what they take back later is
    /// never given again, though all else that said so were lost.
    pub fn began(&mut self, mirror: &str, grant: Grant) -> bool {
        let first = self.began.insert(mirror.to_owned());
        if first {
            self.grants.insert(mirror.to_owned(), grant);
        }
        first
    }

    pub fn grant(&mut self, mirror: &str, grant: Option<Grant>) {
        match grant {
            Some(grant) => self.grants.insert(mirror.to_owned(), grant),
            None => self.grants.remove(mirror),
        };
    }

    /// The yes to what a union says now: `print` is that of its words.
    pub fn granted(&self, mirror: &str, print: &str) -> Option<&Grant> {
        self.grants.get(mirror).filter(|one| one.said == print)
    }

    pub fn pause(&mut self, what: Pause, on: bool) {
        match on {
            true => self.paused.insert(what),
            false => self.paused.remove(&what),
        };
    }

    pub fn paused(&self, mirror: &str, doc: &str, place: &str) -> bool {
        self.paused.iter().any(|one| {
            one.mirror == mirror
                && one.doc.as_deref().is_none_or(|one| one == doc)
                && one.place.as_deref().is_none_or(|one| one == place)
        })
    }

    // Only once the book is down: a text it still named on the disk is a base nobody could join from.
    fn swept(&self, home: &Path) {
        let named: BTreeSet<&str> = self.rows.values().map(|row| row.words.as_str()).collect();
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
