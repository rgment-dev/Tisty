//! A book as it would be had only some of the things it knows of ever been in a file.

use std::collections::BTreeSet;
use std::path::Path;

use super::Book;
use crate::linked::path_key;

impl Book {
    /// `goes` is each of those things now: its file, what signs it and which it is. A file whose words were forgotten
    /// names nobody, so it stays only where one of them goes that had been in that place.
    pub fn of_only<'a>(
        &self,
        its: impl Fn(&str) -> bool,
        goes: impl IntoIterator<Item = (&'a Path, &'a str, &'a str)>,
    ) -> Self {
        let mut bare = self.clone();
        for row in self.rows().filter(|row| !its(&row.doc)) {
            bare.forget(row.spot());
        }
        let rows = &bare.rows;
        bare.begun.retain(|_, one| match &one.row {
            Some(row) => its(&row.doc),
            None => rows.contains_key(&one.key),
        });
        let had: BTreeSet<String> = goes
            .into_iter()
            .filter(|(_, from, doc)| self.been(from, doc))
            .map(|(at, ..)| path_key(at))
            .collect();
        bare.were.retain(|key, _| had.contains(key));
        bare
    }
}

#[cfg(test)]
#[path = "apart_test.rs"]
mod tests;
