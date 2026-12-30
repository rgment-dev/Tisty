//! The passwords of what a plugin hears, covered before it hears them.

use std::hash::{BuildHasher, RandomState};
use std::sync::LazyLock;

use tisty_core::api::sharing::veiled::{Hides, Seal, Veiler};
use tisty_talks::pieces::names;

/// In the place of a line there is only half of.
pub const HALF_A_LINE: &str = "••••••••";

// Marks are told apart only while Tisty runs, as the conversations they are in.
static KEY: LazyLock<[u8; 32]> = LazyLock::new(|| {
    let mut key = [0; 32];
    for (nth, part) in key.chunks_mut(8).enumerate() {
        part.copy_from_slice(&RandomState::new().hash_one(nth).to_be_bytes());
    }
    key
});

pub struct Cover {
    off: bool,
    talk: ulid::Ulid,
}

impl Cover {
    /// Off only for a plugin the person let have them.
    pub fn new(off: bool, talk: ulid::Ulid) -> Self {
        Self { off, talk }
    }

    pub fn is_off(&self) -> bool {
        self.off
    }

    /// The text at that place with what is secret covered, and how many were.
    pub fn over(&self, place: &str, text: &str, hides: Hides) -> (String, u32) {
        self.over_after("", place, text, hides)
    }

    /// The same for what goes on with other lines, in which a password of many may have begun.
    pub fn over_after(&self, before: &str, place: &str, text: &str, hides: Hides) -> (String, u32) {
        if self.off || text.is_empty() {
            return (text.to_owned(), 0);
        }
        let seal = Seal::new(*KEY, format!("talk {} {place}", self.talk));
        let mut veiler = Veiler::new(hides, seal);
        veiler.part(before);
        let covered = veiler.part(text);
        let many = u32::try_from(covered.found.len()).unwrap_or(u32::MAX);
        (covered.text, many)
    }

    /// Whether a name can be said as it is: one with something covered would be no name any more.
    pub fn leaves(&self, name: &str) -> bool {
        self.over("name", name, Hides::Known).1 == 0
    }
}

/// How a text is covered by the files it is about: in one of variables every value is a secret.
pub fn hides<'a>(about: impl IntoIterator<Item = &'a str>) -> Hides {
    of_any(about.into_iter().flat_map(names))
}

/// The same of words that may be code, where the variables of the program are read by a name that looks like a file.
pub fn hides_said<'a>(about: impl IntoIterator<Item = &'a str>) -> Hides {
    let read = |one: &&str| !one.ends_with("process.env") && !one.ends_with("import.meta.env");
    of_any(about.into_iter().flat_map(names).filter(read))
}

fn of_any<'a>(mut names: impl Iterator<Item = &'a str>) -> Hides {
    match names.any(|one| Hides::of(one) == Hides::Every) {
        true => Hides::Every,
        false => Hides::Known,
    }
}
