//! The passwords and keys that would leave with the words of a document, or come into it with those of a file. What
//! becomes of them is for the person to say, and whoever knows what they said is asked each time some would go or come.

use std::fmt;
use std::path::Path;
use std::rc::Rc;

use super::book::one_name;
use super::round::covered;
use super::{Book, Piece, Row, Thing, Ways, Why};
use crate::linked::{on_disk, printed};
use crate::veiled::{
    Found, Hides, Seal, missing, missing_turned, says_more, text_of, told, unnumbered, veiled,
};

/// What would be written outside, and where.
#[derive(Debug, Clone, Copy)]
pub struct Leaving<'a> {
    pub from: &'a str,
    pub doc: &'a str,
    pub root: &'a Path,
    pub at: &'a Path,
    pub part: Option<&'a Piece>,
    pub words: &'a [u8],
    /// Its plugin reads it and makes the file with it.
    pub turned: bool,
}

/// What would be brought into a document, and from where.
#[derive(Debug, Clone, Copy)]
pub struct Arriving<'a> {
    pub from: &'a str,
    pub doc: &'a str,
    pub root: &'a Path,
    pub at: &'a Path,
    /// What the document says now.
    pub had: &'a str,
    pub words: &'a [u8],
    /// Which of its values are judged.
    pub hides: Hides,
    /// Its plugin reads it before the document does.
    pub turned: bool,
    /// Why it comes as it is or not at all: `Why::Marked` or `Why::Showing`.
    pub whole: Option<Why>,
}

impl Arriving<'_> {
    /// The lines of those words where a mark leaves a password in sight. All the words when it may go on in others, or when
    /// that is why it cannot come covered and no line shows it.
    pub fn in_sight(&self, words: &str) -> Vec<String> {
        let left = left_in_sight(&veiled(words, self.hides, &any_seal()).text);
        let goes_on = |line: &String| crate::agent::opens_a_private_key(line);
        let unseen = left.is_empty() && self.whole == Some(Why::Showing);
        match unseen || left.iter().any(goes_on) {
            true => vec![words.to_owned()],
            false => left,
        }
    }

    /// Each of those by its name and its line, with what a mark would leave in sight when that is for the person to say.
    pub fn found(&self) -> Vec<Found> {
        let text = String::from_utf8_lossy(self.words);
        let mut found = veiled(&text, self.hides, &any_seal()).found;
        if self.whole.is_some() {
            let all = crate::agent::secrets_in(text.as_bytes()).into_iter();
            let more = all.filter(|one| found.iter().all(|seen| seen.line != one.line));
            let more: Vec<_> = more
                .map(|one| Found {
                    named: one.named,
                    line: one.line,
                })
                .collect();
            found.extend(more);
        }
        found
    }

    /// What seals its marks, the same each time it comes.
    pub fn about(&self) -> String {
        about(self.from, self.at)
    }
}

pub(super) fn about(from: &str, at: &Path) -> String {
    format!("{from}\0{}", one_name(at))
}

/// What the person said of the passwords and keys that leave and that come.
pub trait Keys: fmt::Debug {
    /// `Why::Keys` while they said nothing of these very ones, and `Why::Secret` when they are to stay in.
    fn let_out(&self, what: &Leaving<'_>) -> Result<(), Why>;
    /// What they come in under: one that hides nothing when they come as they are. `Why::Keys` while it is for the person
    /// to say, `Why::Secret` when they are not to come, and why they cannot come covered while that is
    /// to be said.
    fn let_in(&self, what: &Arriving<'_>) -> Result<Seal, Why>;
    /// Whether they last said that those of that file are not to come, whichever they are: one too long to be looked through
    /// says none of its own.
    fn left_out(&self, what: &Arriving<'_>) -> bool;
}

/// Who knows what they said, or nobody, and then each one waits.
#[derive(Debug, Clone, Default)]
pub struct KeysSaid(pub Option<Rc<dyn Keys>>);

impl PartialEq for KeysSaid {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(one), Some(other)) => Rc::ptr_eq(one, other),
            (one, other) => one.is_none() && other.is_none(),
        }
    }
}

impl Eq for KeysSaid {}

impl Thing<'_> {
    pub(super) fn lets_out(&self, words: &[u8]) -> Result<(), Why> {
        if told(words).is_empty() {
            return Ok(());
        }
        let what = Leaving {
            from: self.from,
            doc: self.doc,
            root: self.root,
            at: &self.at,
            part: self.part,
            words,
            turned: self.shaped.is_some(),
        };
        self.keys.ok_or(Why::Keys)?.let_out(&what)
    }

    /// Which values of its file are judged.
    pub(super) fn hides(&self) -> Hides {
        Hides::of(&self.at.file_name().unwrap_or_default().to_string_lossy())
    }

    /// The same of one that goes both ways and says in its document what it holds: only what reads as a password.
    pub(super) fn hides_since(&self, row: Option<&Row>) -> Hides {
        match row.is_some_and(|row| !row.only_in() && row.doc == self.doc) {
            true => Hides::Known,
            false => self.hides(),
        }
    }

    /// Whether a file its document had under another name still has passwords that only came in covered.
    pub(super) fn left_hidden(&self, book: &Book) -> bool {
        let hides = |row: &Row| match on_disk(&row.at) {
            Ok(None) => false,
            Ok(Some(now)) => self.keys_in(&now, Hides::of(&row.at.to_string_lossy())) != Ok(0),
            Err(_) => true,
        };
        book.rows()
            .any(|row| row.hid > 0 && row.of(self.from, self.doc) && hides(row))
    }

    /// How many passwords a file says, or `Why::Showing` when a mark would not cover one whole.
    pub(super) fn keys_in(&self, words: &[u8], hides: Hides) -> Result<usize, Why> {
        let Some(text) = text_of(words) else {
            return Ok(0);
        };
        let covered = veiled(&text, hides, &any_seal());
        if !left_in_sight(&covered.text).is_empty() {
            return Err(Why::Showing);
        }
        match covered.found.len() {
            0 => Ok(0),
            many => match says_more(words, Some(&covered.text), &|| false) {
                Some(false) => Ok(many),
                _ => Err(Why::Showing),
            },
        }
    }

    /// Under what its passwords come in and how many they are, or none when it comes as it is.
    pub(super) fn comes_in(&self, now: &[u8], hides: Hides) -> Result<Option<(Seal, usize)>, Why> {
        match self.keys_in(now, hides) {
            Ok(0) => Ok(None),
            Ok(many) => {
                let seal = self.lets_into(self.words, now, hides, None)?;
                Ok(seal.hides().then_some((seal, many)))
            }
            Err(why) => self.comes_whole(now, hides, why).map(|()| None),
        }
    }

    /// Whether the person lets in as it is what cannot come covered, for that reason.
    pub(super) fn comes_whole(&self, now: &[u8], hides: Hides, why: Why) -> Result<(), Why> {
        match self.keys.is_some() && !self.lets_into(self.words, now, hides, Some(why))?.hides() {
            true => Ok(()),
            false => Err(why),
        }
    }

    /// The same as `Keys::let_in`, or that they do not come where nobody can tell.
    fn lets_into(
        &self,
        had: &str,
        words: &[u8],
        hides: Hides,
        whole: Option<Why>,
    ) -> Result<Seal, Why> {
        let keys = self.keys.ok_or(Why::Secret)?;
        keys.let_in(&self.arriving(had, words, (hides, whole)))
    }

    fn arriving<'a>(
        &'a self,
        had: &'a str,
        words: &'a [u8],
        (hides, whole): (Hides, Option<Why>),
    ) -> Arriving<'a> {
        Arriving {
            from: self.from,
            doc: self.doc,
            root: self.root,
            at: &self.at,
            had,
            words,
            hides,
            turned: self.shaped.is_some(),
            whole,
        }
    }

    pub(super) fn left_out(&self) -> bool {
        let what = self.arriving("", &[], (self.hides(), None));
        self.keys.is_some_and(|keys| keys.left_out(&what))
    }

    /// Why a file is not to be written over: it has a password that neither its document says nor anybody was told of, or
    /// nobody could look.
    pub(super) fn over(&self, book: &Book, there: Option<&str>, now: Option<&[u8]>) -> Option<Why> {
        let there = there?;
        let known = |row: &Row| row.hid == 0 && row.file == there;
        match now {
            _ if book.row(&self.at).is_some_and(known) => None,
            None => Some(Why::TooBig),
            Some(now) => {
                let hides = self.hides();
                let shows = self.keys_in(now, hides).is_err() && !self.says_in_sight(now, hides);
                (shows || self.lacks(now, hides) > 0).then_some(Why::Secret)
            }
        }
    }

    /// Whether its document says too what a mark would leave in sight of a file.
    fn says_in_sight(&self, now: &[u8], hides: Hides) -> bool {
        let what = self.arriving("", now, (hides, Some(Why::Showing)));
        let said = what.in_sight(self.words);
        text_of(now).is_some_and(|text| what.in_sight(&text).iter().all(|one| said.contains(one)))
    }

    /// Whether its plugin is to turn the passwords of its file as they are. A long file is not looked through here, and its
    /// own always go covered.
    pub(super) fn bares(&self, now: Option<&[u8]>) -> Result<bool, Why> {
        let Some(now) = now else {
            return Ok(false);
        };
        // Its plugin has read none of them, whatever the document says.
        let hides = self.hides();
        let many = self.keys_in(now, hides);
        if many == Ok(0) {
            return Ok(false);
        }
        // They went out through it as the person said, so it has read those very ones.
        let went = many.is_ok() && self.ways.out && self.lacks(now, hides) == 0;
        Ok(went && self.lets_out(self.words.as_bytes()).is_ok()
            || self.comes_in(now, hides)?.is_none())
    }

    /// Whether a file its plugin made says a password that its document does not.
    pub(super) fn adds(&self, file: &[u8]) -> bool {
        let known = |text: &str| missing_turned(text, self.words) == 0;
        !told(file).is_empty() && !text_of(file).is_some_and(|text| known(&text))
    }

    /// How many passwords of a file its document does not say.
    pub(super) fn lacks(&self, now: &[u8], hides: Hides) -> usize {
        text_of(now).map_or(0, |text| missing(&text, hides, self.words))
    }

    /// Its ways, with none out while its file has passwords that came in covered.
    pub(super) fn ways_with(&self, book: &Book, base: Option<&Row>, there: bool) -> Ways {
        let covered = match base {
            // With its file gone there is nothing to write over.
            Some(row) => row.hid > 0 && there,
            None => self.left_hidden(book),
        };
        Ways {
            out: self.ways.out && !covered,
            ..self.ways
        }
    }

    /// What was agreed of a file whose passwords came in covered, brought again once they may come as they are.
    pub(super) fn uncovered(&self, row: Row, now: Option<&[u8]>) -> Row {
        let bare = |now: &[u8]| printed(now) == row.file && self.hidden(Some(&row), Some(now)) == 0;
        let dropped = row.dropped && self.shaped.is_some();
        match row.hid > 0 && !dropped && now.is_some_and(bare) {
            true => Row {
                file: String::new(),
                ..row
            },
            false => row,
        }
    }

    /// How many passwords keep its file from being written, once they came in covered. The person writing them in the
    /// document says nothing of the file.
    pub(super) fn hidden(&self, row: Option<&Row>, now: Option<&[u8]>) -> usize {
        let Some(now) = now.filter(|_| row.is_some_and(|row| row.hid > 0)) else {
            return 0;
        };
        let hides = self.hides();
        match self.keys_in(now, hides) {
            Ok(0) => 0,
            many => match self.lets_into("", now, hides, why_whole(now, many)) {
                Ok(seal) if !seal.hides() => 0,
                _ => many.unwrap_or(1),
            },
        }
    }
}

/// Why a file with so many passwords cannot come covered, or none when it can.
fn why_whole(now: &[u8], many: Result<usize, Why>) -> Option<Why> {
    match covered(now) {
        true => Some(Why::Marked),
        false => many.err(),
    }
}

fn left_in_sight(covered: &str) -> Vec<String> {
    // The number of a mark reads as a password too.
    let text = unnumbered(covered);
    let lines: Vec<&str> = text.lines().collect();
    let told = crate::agent::secrets_in(text.as_bytes()).into_iter();
    told.filter_map(|one| lines.get(one.line - 1).map(|line| (*line).to_owned()))
        .collect()
}

/// For what is only counted or set side by side, since its marks are told to nobody.
pub(super) fn any_seal() -> Seal {
    Seal::new([0; 32], "")
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// One that no mark covers.
    pub const IN_A_LINK: &str = "https://h.example/?token=-----BEGIN PRIVATE KEY-----&x=1\n";

    /// A person who said that of whatever goes, and of whatever comes when it is `Ok`: that it comes covered.
    #[derive(Debug)]
    pub struct Says(pub Result<(), Why>);

    /// One who said that of what comes as it is or not at all, or nothing yet.
    #[derive(Debug)]
    pub struct Whole(pub Option<Result<(), Why>>);

    impl Keys for Whole {
        fn let_out(&self, _: &Leaving<'_>) -> Result<(), Why> {
            Ok(())
        }

        fn let_in(&self, what: &Arriving<'_>) -> Result<Seal, Why> {
            let why = what.whole.ok_or(Why::Failed)?;
            self.0.unwrap_or(Err(why)).map(|()| Seal::open())
        }

        fn left_out(&self, _: &Arriving<'_>) -> bool {
            self.0 == Some(Err(Why::Secret))
        }
    }

    /// One who said that of whatever comes, and lets all go: whether it comes as it is.
    #[derive(Debug)]
    pub struct Brings(pub Result<bool, Why>);

    impl Keys for Brings {
        fn let_out(&self, _: &Leaving<'_>) -> Result<(), Why> {
            Ok(())
        }

        fn let_in(&self, what: &Arriving<'_>) -> Result<Seal, Why> {
            self.0.map(|bare| match bare {
                true => Seal::open(),
                false => Seal::new([7; 32], what.from),
            })
        }

        fn left_out(&self, _: &Arriving<'_>) -> bool {
            self.0 == Err(Why::Secret)
        }
    }

    impl Keys for Says {
        fn let_out(&self, _: &Leaving<'_>) -> Result<(), Why> {
            self.0
        }

        fn let_in(&self, _: &Arriving<'_>) -> Result<Seal, Why> {
            self.0.map(|()| any_seal())
        }

        fn left_out(&self, _: &Arriving<'_>) -> bool {
            self.0 == Err(Why::Secret)
        }
    }
}
