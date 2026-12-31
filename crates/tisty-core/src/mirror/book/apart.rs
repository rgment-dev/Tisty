//! A book as it would be had only some of the things it knows of ever been in a file.

use super::Book;

impl Book {
    /// A file whose words were forgotten stays only where it is known to have been of one of those.
    pub fn of_only(&self, its: impl Fn(&str) -> bool) -> Self {
        let mut bare = self.clone();
        for row in self.rows().filter(|row| !its(&row.doc)) {
            bare.forget(row.spot());
        }
        let rows = &bare.rows;
        bare.begun.retain(|_, one| match &one.row {
            Some(row) => its(&row.doc),
            None => std::iter::once(&one.key)
                .chain(&one.also)
                .any(|key| rows.contains_key(key)),
        });
        let was_of = &bare.were_of;
        bare.were
            .retain(|key, _| was_of.get(key).is_some_and(|doc| its(doc)));
        bare
    }
}

#[cfg(test)]
#[path = "apart_test.rs"]
mod tests;
