//! The passwords and keys that would leave with the words of a document, or come into it with those of a file. What
//! becomes of them is for the person to say, and whoever knows what they said is asked each time some would go or come.

use std::fmt;
use std::path::Path;
use std::rc::Rc;

use super::book::one_name;
use super::{Book, Piece, Row, Thing, Ways, Why};
use crate::linked::{on_disk, printed};
use crate::veiled::{Hides, Seal, missing, missing_turned, says_more, text_of, told, veiled};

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
}

impl Arriving<'_> {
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
    /// to say, and `Why::Secret` when they are not to come.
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

    /// How many passwords a file says. One that a mark would not cover whole does not come in.
    pub(super) fn keys_in(&self, words: &[u8], hides: Hides) -> Result<usize, Why> {
        let Some(text) = text_of(words) else {
            return Ok(0);
        };
        let covered = veiled(&text, hides, &any_seal());
        match covered.found.len() {
            0 => Ok(0),
            many => match says_more(words, Some(&covered.text), &|| false) {
                Some(false) => Ok(many),
                _ => Err(Why::Secret),
            },
        }
    }

    /// The same as `Keys::let_in`, or that they do not come where nobody can tell.
    pub(super) fn lets_in(&self, words: &[u8], hides: Hides) -> Result<Seal, Why> {
        self.lets_into(self.words, words, hides)
    }

    fn lets_into(&self, had: &str, words: &[u8], hides: Hides) -> Result<Seal, Why> {
        let keys = self.keys.ok_or(Why::Secret)?;
        keys.let_in(&self.arriving(had, words, hides))
    }

    fn arriving<'a>(&'a self, had: &'a str, words: &'a [u8], hides: Hides) -> Arriving<'a> {
        Arriving {
            from: self.from,
            doc: self.doc,
            root: self.root,
            at: &self.at,
            had,
            words,
            hides,
            turned: self.shaped.is_some(),
        }
    }

    pub(super) fn left_out(&self) -> bool {
        let what = self.arriving("", &[], self.hides());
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
            Some(now) => (self.lacks(now, self.hides()) > 0).then_some(Why::Secret),
        }
    }

    /// Whether its plugin is to turn the passwords of its file as they are. A long file is not looked through here, and its
    /// own always go covered.
    pub(super) fn bares(&self, now: Option<&[u8]>) -> Result<bool, Why> {
        let Some(now) = now else {
            return Ok(false);
        };
        // Its plugin has read none of them, whatever the document says.
        let hides = self.hides();
        if self.keys_in(now, hides)? == 0 {
            return Ok(false);
        }
        // They went out through it as the person said, so it has read those very ones.
        let went = self.ways.out && self.lacks(now, hides) == 0;
        Ok(went && self.lets_out(self.words.as_bytes()).is_ok()
            || !self.lets_in(now, hides)?.hides())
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
            Ok(_)
                if self
                    .lets_into("", now, hides)
                    .is_ok_and(|seal| !seal.hides()) =>
            {
                0
            }
            Ok(many) => many,
            Err(_) => 1,
        }
    }
}

/// For what is only counted or set side by side, since its marks are told to nobody.
pub(super) fn any_seal() -> Seal {
    Seal::new([0; 32], "")
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A person who said that of whatever goes, and of whatever comes when it is `Ok`: that it comes covered.
    #[derive(Debug)]
    pub struct Says(pub Result<(), Why>);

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
