use std::io::Write;
use std::path::Path;

use tisty_sync::{NAMED, Trouble};

use crate::{Changes, Expect, Hitch, Limits, Remote, Seen, Watch};

/// A place read, tidied and left with a word, and never given a copy: what a machine gets where it may not write in the clear.
pub struct Withheld<R>(pub R);

// The word that everyone moved on and the shape of a place already there hold nothing of the person's.
fn holds_no_copy(name: &str, expect: &Expect) -> bool {
    name == tisty_core::moved::NAMED || (name == NAMED && matches!(expect, Expect::Revision(_)))
}

fn withheld(name: &str) -> Hitch {
    Hitch::Barred(Trouble::Sealed(name.to_string()))
}

impl<R: Remote> Remote for Withheld<R> {
    fn limits(&self) -> Limits {
        self.0.limits()
    }

    fn list(&self, under: &str) -> Result<Vec<Seen>, Hitch> {
        self.0.list(under)
    }

    fn fetch(&self, name: &str, from: u64, into: &mut dyn Write) -> Result<Seen, Hitch> {
        self.0.fetch(name, from, into)
    }

    fn put(&self, name: &str, from: &Path, expect: Expect) -> Result<Seen, Hitch> {
        match holds_no_copy(name, &expect) {
            true => self.0.put(name, from, expect),
            false => Err(withheld(name)),
        }
    }

    fn delete(&self, name: &str, expect: Option<&str>) -> Result<(), Hitch> {
        self.0.delete(name, expect)
    }

    fn renamed(&self, from: &str, _: &str) -> Result<(), Hitch> {
        Err(withheld(from))
    }

    fn hash_of(&self, local: &Path) -> std::io::Result<String> {
        self.0.hash_of(local)
    }

    fn about(&self, name: &str) -> Result<Option<Seen>, Hitch> {
        self.0.about(name)
    }

    fn changes(&self, since: Option<&str>) -> Result<Changes, Hitch> {
        self.0.changes(since)
    }

    fn hears(&self, since: &str) -> Option<Box<dyn Watch>> {
        self.0.hears(since)
    }

    fn lends(&self, name: &str) -> Result<Option<String>, Hitch> {
        self.0.lends(name)
    }

    fn room(&self) -> Result<Option<u64>, Hitch> {
        self.0.room()
    }

    fn spent_beyond(&self) -> u64 {
        self.0.spent_beyond()
    }

    fn moved_on(&self) {
        self.0.moved_on();
    }

    fn root(&self) -> &str {
        self.0.root()
    }

    fn mark_up(&self) -> Result<(), Hitch> {
        self.0.mark_up()
    }

    fn beneath(&self) -> Option<&dyn Remote> {
        self.0.beneath()
    }
}

#[cfg(test)]
#[path = "withheld_test.rs"]
mod tests;
