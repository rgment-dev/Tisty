//! What already calls a script in a file, from before pieces were put there: a piece that calls the same one takes its
//! place, so the script runs once.

use std::fmt::Debug;
use std::path::Path;
use std::rc::Rc;

use super::{Line, Thing, Why};

pub trait Earlier: Debug {
    /// The file without what calls already those scripts in it, and nothing when none does. A `Why` is that it cannot be
    /// taken out well: then both stay as they are.
    fn without(
        &self,
        from: &str,
        at: &Path,
        text: &str,
        lines: &[Line],
    ) -> Result<Option<String>, Why>;
}

/// Who knows what there is, or nobody, and then a piece takes the place of nothing.
#[derive(Debug, Clone, Default)]
pub struct EarlierHere(pub Option<Rc<dyn Earlier>>);

impl PartialEq for EarlierHere {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(one), Some(other)) => Rc::ptr_eq(one, other),
            (one, other) => one.is_none() && other.is_none(),
        }
    }
}

impl Eq for EarlierHere {}

/// The scripts a thing calls, and who knows what called them before.
#[derive(Debug, Clone, Copy)]
pub struct Calling<'a> {
    pub lines: &'a [Line],
    pub earlier: &'a dyn Earlier,
}

impl Thing<'_> {
    pub(super) fn without_earlier(&self, text: &str) -> Result<Option<String>, Why> {
        match self.calling {
            Some(one) => one.earlier.without(self.from, &self.at, text, one.lines),
            None => Ok(None),
        }
    }
}

#[cfg(test)]
#[path = "earlier_test.rs"]
mod tests;
