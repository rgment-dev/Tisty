//! What the person may say of the passwords and keys found in what a plugin reads, and what they said already.

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};
use tisty_core::api::sharing::veiled::Found;

pub(crate) mod kept;
pub(crate) mod readers;

#[cfg(test)]
use kept::Kept;
pub use readers::{Outlets, Readers};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Word {
    Covered,
    LeftOut,
    AsIs,
}

/// Where what holds them goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Toward {
    /// To the plugin, which reads it.
    Read,
    /// To a document of Tisty's, which others read.
    In,
    /// The same, of a file that has marks already: one more would be taken for another of them.
    Marked,
    /// The same, of one with a password that a mark would leave in sight.
    Showing,
    /// To a file of the person's. Covered, its mark would be written there in place of the password.
    Out,
    /// To the plugin, which reads it and makes a file of the person's with it.
    Shaped,
}

impl Toward {
    pub(crate) const EVERY: [Self; 6] = [
        Self::Read,
        Self::In,
        Self::Marked,
        Self::Showing,
        Self::Out,
        Self::Shaped,
    ];

    /// Whether a document of Tisty's has it in the end.
    pub const fn into_tisty(self) -> bool {
        matches!(self, Self::In | Self::Marked | Self::Showing)
    }

    /// What can be done with them, and first what is done when nobody says.
    pub(crate) const fn offers(self, passes: bool) -> &'static [Word] {
        match (self, passes) {
            (Self::Out, _) | (Self::Marked | Self::Showing | Self::Shaped, true) => {
                &[Word::LeftOut, Word::AsIs]
            }
            (Self::Marked | Self::Showing | Self::Shaped, false) => &[Word::LeftOut],
            (Self::In, false) => &[Word::Covered, Word::LeftOut],
            (Self::Read | Self::In, _) => &[Word::Covered, Word::LeftOut, Word::AsIs],
        }
    }
}

/// One thing with something in it that reads as a password.
#[derive(Debug, Clone)]
pub struct Holding {
    /// That very thing as it stands: once it changes, it is another one.
    pub about: String,
    /// What the person knows it by.
    pub title: String,
    pub found: Vec<Found>,
    /// Those very ones, by `veiled::prints`. What is said in a review holds for them alone, so without any it is not kept.
    pub keys: BTreeSet<String>,
}

/// Where it comes from, and what else will.
#[derive(Debug, Clone)]
pub struct Source {
    pub toward: Toward,
    pub place: String,
    pub title: String,
    /// Where it leads now.
    pub mark: String,
    pub kind: SourceKind,
    /// Whether it is still there once this is over, so what is said of it may be kept.
    pub stays: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SourceKind {
    Folder,
    Attached,
    #[cfg_attr(not(tisty_flag = "plugin_talks"), allow(dead_code))]
    Talk,
}

/// What the person said already of what a mirror brings into a document or its plugin turns into a file, for a round, which asks nobody, or of
/// all that comes from there when it is of none. `now` are those that read it there.
pub fn said_in_a_round(
    private: &Path,
    plugin: &Outlets,
    (from, one): (&Source, Option<&Holding>),
    now: &Readers,
) -> Option<Word> {
    let offered = from.toward.offers(plugin.passes);
    kept::said(private, &plugin.id, from, one, (now, offered))
}

/// The same of what goes to a folder of the person's. Anything of theirs reads there, so nobody new ever does.
pub fn said_going_out(private: &Path, id: &str, from: &Source, one: &Holding) -> Option<Word> {
    let offered = Toward::Out.offers(false);
    kept::said(private, id, from, Some(one), (&Readers::default(), offered))
}

#[cfg(test)]
pub fn says_going_out(private: &Path, id: &str, from: &Source, one: Option<&Holding>, word: Word) {
    says(private, id, (from, one), word, &Readers::default());
}

#[cfg(test)]
pub fn says(
    private: &Path,
    id: &str,
    (from, one): (&Source, Option<&Holding>),
    word: Word,
    told: &Readers,
) {
    kept::keep(private, id, vec![Kept::of(from, one, word, told)]).unwrap();
}
