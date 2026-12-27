use std::io::Write;
use std::path::Path;

use tisty_sync::{NAMED, Trouble};

use crate::{Changes, Expect, Hitch, Limits, Remote, Seen, Watch};

/// Asked before each copy goes up, and what it answers keeps that copy here.
pub type May = Box<dyn Fn() -> Result<(), Hitch> + Send + Sync>;

/// A place read, tidied and left with a word, and given a copy only while it may be.
pub struct Guarded<R> {
    inner: R,
    may: May,
}

impl<R: Remote> Guarded<R> {
    pub fn asking(inner: R, may: May) -> Self {
        Self { inner, may }
    }

    /// Never given a copy: what a machine gets where it may not write in the clear.
    pub fn withheld(inner: R) -> Self {
        let named = inner.root().to_string();
        Self::asking(
            inner,
            Box::new(move || Err(Hitch::Barred(Trouble::Sealed(named.clone())))),
        )
    }
}

// The word that everyone moved on, the shape of a place already there and the mark of a key done with hold nothing of the
// person's.
fn holds_no_copy(name: &str, from: &Path, expect: &Expect) -> bool {
    name == tisty_core::moved::NAMED
        || (name == NAMED && matches!(expect, Expect::Revision(_)))
        || crate::marks::says_done_with(name, from)
}

impl<R: Remote> Remote for Guarded<R> {
    fn limits(&self) -> Limits {
        self.inner.limits()
    }

    fn list(&self, under: &str) -> Result<Vec<Seen>, Hitch> {
        self.inner.list(under)
    }

    fn fetch(&self, name: &str, from: u64, into: &mut dyn Write) -> Result<Seen, Hitch> {
        self.inner.fetch(name, from, into)
    }

    fn put(&self, name: &str, from: &Path, expect: Expect) -> Result<Seen, Hitch> {
        if !holds_no_copy(name, from, &expect) {
            (self.may)()?;
        }
        self.inner.put(name, from, expect)
    }

    fn delete(&self, name: &str, expect: Option<&str>) -> Result<(), Hitch> {
        self.inner.delete(name, expect)
    }

    fn renamed(&self, from: &str, to: &str) -> Result<(), Hitch> {
        (self.may)()?;
        self.inner.renamed(from, to)
    }

    fn hash_of(&self, local: &Path) -> std::io::Result<String> {
        self.inner.hash_of(local)
    }

    fn about(&self, name: &str) -> Result<Option<Seen>, Hitch> {
        self.inner.about(name)
    }

    fn changes(&self, since: Option<&str>) -> Result<Changes, Hitch> {
        self.inner.changes(since)
    }

    fn hears(&self, since: &str) -> Option<Box<dyn Watch>> {
        self.inner.hears(since)
    }

    fn lends(&self, name: &str) -> Result<Option<String>, Hitch> {
        self.inner.lends(name)
    }

    fn room(&self) -> Result<Option<u64>, Hitch> {
        self.inner.room()
    }

    fn spent_beyond(&self) -> u64 {
        self.inner.spent_beyond()
    }

    fn moved_on(&self) {
        self.inner.moved_on();
    }

    fn root(&self) -> &str {
        self.inner.root()
    }

    fn mark_up(&self) -> Result<(), Hitch> {
        self.inner.mark_up()
    }

    fn other_keys_emptied(&self, turned: u32) -> Result<usize, Hitch> {
        self.inner.other_keys_emptied(turned)
    }

    fn beneath(&self) -> Option<&dyn Remote> {
        self.inner.beneath()
    }
}

#[cfg(test)]
#[path = "guarded_test.rs"]
mod tests;
