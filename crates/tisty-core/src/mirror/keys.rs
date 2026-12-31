//! The passwords and keys that would leave with the words of a document. Whether they may is for the person to say, and
//! whoever knows what they said is asked each time some would go.

use std::fmt;
use std::path::Path;
use std::rc::Rc;

use super::{Piece, Thing, Why};

/// What would be written outside, and where.
#[derive(Debug, Clone, Copy)]
pub struct Leaving<'a> {
    pub from: &'a str,
    pub doc: &'a str,
    pub root: &'a Path,
    pub at: &'a Path,
    pub part: Option<&'a Piece>,
    pub words: &'a [u8],
}

/// What the person said of the passwords and keys that leave.
pub trait Keys: fmt::Debug {
    /// `Why::Keys` while they said nothing of these very ones, and `Why::Secret` when they are to stay in.
    fn let_out(&self, what: &Leaving<'_>) -> Result<(), Why>;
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
        if crate::veiled::told(words).is_empty() {
            return Ok(());
        }
        // A yes is to the folder, and its plugin would read them too.
        if self.shaped.is_some() {
            return Err(Why::Secret);
        }
        let what = Leaving {
            from: self.from,
            doc: self.doc,
            root: self.root,
            at: &self.at,
            part: self.part,
            words,
        };
        self.keys.ok_or(Why::Keys)?.let_out(&what)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A person who said that of whatever goes.
    #[derive(Debug)]
    pub struct Says(pub Result<(), Why>);

    impl Keys for Says {
        fn let_out(&self, _: &Leaving<'_>) -> Result<(), Why> {
            self.0
        }
    }
}
