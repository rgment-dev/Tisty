//! What a mirror did by itself, for the person who chose to be told of it instead of asked.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Duration;

use tisty_core::api::syncing::mirror::{Act, Stood};
use tisty_core::text::title_said;

use crate::native;

/// By the plugin that keeps the mirror and the mirror's key. Each whose person wants to be told is in it, though it did
/// nothing.
pub type Alone = BTreeMap<(String, String), Did>;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Did {
    files: BTreeSet<PathBuf>,
    docs: BTreeSet<String>,
    places: BTreeSet<String>,
}

impl Did {
    /// Nothing for what only waits, or changed neither side.
    pub fn of(one: &Stood, place: &str) -> Option<Self> {
        let (file, doc) = match one.act {
            Act::Write | Act::Leave => (true, false),
            Act::Bring => (false, true),
            Act::Weave => (true, true),
            Act::Rest | Act::Note | Act::Wait(_) => return None,
        };
        Some(Self {
            files: file.then(|| one.at.clone()).into_iter().collect(),
            docs: doc.then(|| one.doc.clone()).into_iter().collect(),
            places: [place.to_owned()].into(),
        })
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.docs.is_empty()
    }

    pub fn more(&mut self, other: Self) {
        self.files.extend(other.files);
        self.docs.extend(other.docs);
        self.places.extend(other.places);
    }

    /// How many, and in which folders. Never the name of a file, which may say what nobody else should read.
    pub fn said(&self, lang: &str) -> String {
        let places: Vec<String> = self.places.iter().map(|one| title_said(one)).collect();
        let mut said = vec![native::with(
            lang,
            "mirrorDid",
            &[("places", &places.join(", "))],
        )];
        let counts = [
            ("mirrorDidFiles", self.files.len()),
            ("mirrorDidDocs", self.docs.len()),
        ];
        for (key, many) in counts.into_iter().filter(|(_, many)| *many > 0) {
            said.push(native::with(lang, key, &[("n", &many.to_string())]));
        }
        said.join(" ")
    }
}

/// What came of telling the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    /// They were told, or want no notices.
    Done,
    /// It waits for another time, which is this far when anybody knows.
    Later(Option<Duration>),
}

/// What is still to be told.
#[derive(Debug, Default)]
pub struct Telling(Alone);

impl Telling {
    /// One notice for each mirror, with all it did since the last. Gives back how long until another look is worth it.
    /// What waits of one the person no longer wants to be told of is let go.
    pub fn go(
        &mut self,
        new: Option<Alone>,
        mut tells: impl FnMut(&str, &str, &Did) -> Heard,
    ) -> Option<Duration> {
        if let Some(new) = new {
            self.0.retain(|mirror, _| new.contains_key(mirror));
            for (mirror, did) in new.into_iter().filter(|(_, did)| !did.is_empty()) {
                self.0.entry(mirror).or_default().more(did);
            }
        }
        let mut soonest: Option<Duration> = None;
        self.0
            .retain(|(plugin, mirror), did| match tells(plugin, mirror, did) {
                Heard::Done => false,
                Heard::Later(wait) => {
                    soonest = soonest.into_iter().chain(wait).min();
                    true
                }
            });
        soonest
    }
}

#[cfg(test)]
#[path = "telling_test.rs"]
mod tests;
