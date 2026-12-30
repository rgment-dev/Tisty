//! The passwords of what a plugin hears, covered before it hears them.

use std::hash::{BuildHasher, RandomState};
use std::sync::LazyLock;

use tisty_core::api::sharing::veiled::{Found, Hides, Seal, Veiler};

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
    talk: ulid::Ulid,
}

impl Cover {
    pub fn new(talk: ulid::Ulid) -> Self {
        Self { talk }
    }

    /// The text at that place with what is secret covered, and what was.
    pub fn over(&self, place: &str, text: &str, hides: Hides) -> (String, Vec<Found>) {
        self.over_after("", place, text, hides)
    }

    /// The same for what goes on with other lines, in which a password of many may have begun.
    pub fn over_after(
        &self,
        before: &str,
        place: &str,
        text: &str,
        hides: Hides,
    ) -> (String, Vec<Found>) {
        if text.is_empty() {
            return (String::new(), Vec::new());
        }
        let seal = Seal::new(*KEY, format!("talk {} {place}", self.talk));
        let mut veiler = Veiler::new(hides, seal);
        veiler.part(before);
        let covered = veiler.part(text);
        (covered.text, covered.found)
    }

    /// Whether a name can be said as it is: one with something covered would be no name any more.
    pub fn leaves(&self, name: &str) -> bool {
        self.over("name", name, Hides::Known).1.is_empty()
    }
}

/// How a text is covered by the files it is about: in one of variables every value is a secret.
pub fn hides<'a>(names: impl IntoIterator<Item = &'a str>) -> Hides {
    let quoted = |one: char| matches!(one, '"' | '\'' | '`' | '(' | ')' | ',' | ';' | ':');
    let mut names = names.into_iter().flat_map(str::split_whitespace);
    match names.any(|one| Hides::of(one.trim_matches(quoted)) == Hides::Every) {
        true => Hides::Every,
        false => Hides::Known,
    }
}
