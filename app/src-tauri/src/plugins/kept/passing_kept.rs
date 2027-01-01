//! What the person wants done, from now on, with the passwords found in one place, or in one file of it.

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use super::readers::Readers;
use super::{Holding, Source, Toward, Word};

/// As `Paths::plugin_passing` has it.
const KEPT: &str = "addon-passing";
/// Of the files of one place. Past them the oldest goes, and is asked again.
const MOST_FILES: usize = 1_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    pub toward: Toward,
    pub place: String,
    /// The very file it was said of, or none when it was of whatever comes from there.
    pub about: Option<String>,
    /// The keys they saw in it. Another one there was never told to them.
    pub keys: BTreeSet<String>,
    pub word: Word,
    /// What the place is called, for the person to know it by.
    pub title: String,
    /// Where it led then. Another one that takes its name is another place.
    pub mark: String,
    /// Who could read them when they said so.
    pub readers: Readers,
}

impl Kept {
    pub fn of(from: &Source, one: Option<&Holding>, word: Word, readers: &Readers) -> Self {
        Self {
            toward: from.toward,
            place: from.place.clone(),
            about: one.map(|one| one.about.clone()),
            keys: one.map(|one| one.keys.clone()).unwrap_or_default(),
            word,
            title: from.title.clone(),
            mark: from.mark.clone(),
            readers: readers.clone(),
        }
    }

    fn at(&self) -> (Toward, &str, Option<&str>) {
        (self.toward, &self.place, self.about.as_deref())
    }

    /// «As it is» holds only while nobody new could read it, nor by a new way, and of a whole place only while nobody who
    /// reads there could send it away.
    fn holds(
        &self,
        from: &Source,
        one: Option<&Holding>,
        (now, offered): (&Readers, &[Word]),
    ) -> bool {
        let known = || now.within(&self.readers) && (self.about.is_some() || !now.may_send());
        let seen = one.is_none_or(|one| !one.keys.is_empty() && one.keys.is_subset(&self.keys));
        self.mark == from.mark
            && seen
            && offered.contains(&self.word)
            && (self.word != Word::AsIs || known())
    }
}

/// What is said of the passwords of a place is kept under this.
pub fn source_of(place: &str) -> String {
    format!("place {place}")
}

const fn lets_through(word: Word) -> u8 {
    match word {
        Word::LeftOut => 0,
        Word::Covered => 1,
        Word::AsIs => 2,
    }
}

fn file(private: &Path, id: &str) -> PathBuf {
    private.join(KEPT).join(format!("{id}.json"))
}

static WRITING: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    WRITING.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn all(private: &Path, id: &str) -> std::io::Result<Vec<Kept>> {
    match std::fs::read(file(private, id)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(Into::into),
        Err(why) if why.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(why) => Err(why),
    }
}

fn changed(private: &Path, id: &str, change: impl FnOnce(&mut Vec<Kept>)) -> std::io::Result<()> {
    let _one = alone();
    // Nothing is lost with one that cannot be read: the person is asked again.
    let mut kept = all(private, id).unwrap_or_default();
    change(&mut kept);
    std::fs::create_dir_all(private.join(KEPT))?;
    tisty_core::store::write_atomic(&file(private, id), &serde_json::to_vec(&kept)?)
        .map_err(std::io::Error::other)
}

pub fn keep(private: &Path, id: &str, new: Vec<Kept>) -> std::io::Result<()> {
    changed(private, id, |all| {
        let mut gone = Vec::new();
        for one in new {
            all.retain(|was| was.at() != one.at());
            let (toward, place) = (one.toward, one.place.clone());
            all.push(one);
            let beside =
                |was: &Kept| was.about.is_some() && was.toward == toward && was.place == place;
            if all.iter().filter(|was| beside(was)).count() > MOST_FILES
                && let Some(oldest) = all.iter().position(beside)
            {
                gone.push(all.remove(oldest));
            }
        }
        // One left out and forgotten would follow its place, which lets it through as it is.
        let let_through = |was: &Kept| {
            let of = |one: &Kept| one.toward == was.toward && one.place == was.place;
            let left = |one: &Kept| one.word != Word::AsIs && of(one);
            was.about.is_none() && was.word == Word::AsIs && gone.iter().any(left)
        };
        all.retain(|was| !let_through(was));
    })
}

fn let_go_of(private: &Path, id: &str, gone: impl Fn(&Kept) -> bool) -> std::io::Result<()> {
    match all(private, id) {
        Ok(all) if !all.iter().any(&gone) => Ok(()),
        _ => changed(private, id, |all| all.retain(|one| !gone(one))),
    }
}

/// All that was said of that place, and of its files, in one sense or in every one.
pub fn let_go(
    private: &Path,
    id: &str,
    place: &str,
    toward: Option<Toward>,
) -> std::io::Result<()> {
    let_go_of(private, id, |one| {
        one.place == place && toward.is_none_or(|toward| one.toward == toward)
    })
}

/// What was said of those keys in that very file, or else of all that comes from there. What no longer holds is forgotten
/// the first time that is so.
pub fn said(
    private: &Path,
    id: &str,
    from: &Source,
    one: Option<&Holding>,
    by: (&Readers, &[Word]),
) -> Option<Word> {
    let all = all(private, id).ok()?;
    let mut most = Word::AsIs;
    for one in one.map(Some).into_iter().chain([None]) {
        let about = one.map(|one| one.about.as_str());
        let at = (from.toward, from.place.as_str(), about);
        let Some(kept) = all.iter().find(|kept| kept.at() == at) else {
            continue;
        };
        if kept.holds(from, one, by) {
            return (lets_through(kept.word) <= lets_through(most)).then_some(kept.word);
        }
        // With another key it goes by the word of its place, but never further than its own: that is asked again.
        if about.is_some() && kept.word != Word::AsIs && kept.mark == from.mark {
            most = kept.word;
            continue;
        }
        // That very one: the person may have said another thing since it was read.
        let _ = let_go_of(private, id, |was| was == kept);
    }
    None
}

/// What was said of that very file, and whether it was of all the keys it has now.
pub fn said_of_it(private: &Path, id: &str, from: &Source, one: &Holding) -> Option<(Word, bool)> {
    let at = (from.toward, from.place.as_str(), Some(one.about.as_str()));
    let all = all(private, id).ok()?;
    let kept = all.iter().find(|kept| kept.at() == at);
    let kept = kept.filter(|kept| kept.mark == from.mark)?;
    Some((kept.word, one.keys.is_subset(&kept.keys)))
}

/// Whether the last they said of that very file, or else of all that comes from there, is to leave it out, whatever its
/// keys are now.
pub fn left_out(private: &Path, id: &str, from: &Source, about: &str) -> bool {
    let all = all(private, id).unwrap_or_default();
    let word = |about: Option<&str>| {
        let at = (from.toward, from.place.as_str(), about);
        let kept = all.iter().find(|kept| kept.at() == at);
        kept.filter(|kept| kept.mark == from.mark)
            .map(|kept| kept.word)
    };
    // «As it is» was said of the keys it had then.
    let of_it = word(Some(about)).filter(|word| *word != Word::AsIs);
    of_it.or_else(|| word(None)) == Some(Word::LeftOut)
}

/// A removed plugin takes it along: another one with its id is asked about anew.
pub fn forget(private: &Path, id: &str) -> std::io::Result<()> {
    let _one = alone();
    match std::fs::remove_file(file(private, id)) {
        Err(why) if why.kind() != ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

#[cfg(test)]
#[path = "passing_kept_test.rs"]
mod tests;
