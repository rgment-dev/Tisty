//! A file of a form Tisty does not know, given by parts to whoever knows it, and how far it was read, so that only what
//! is new comes in. Who that is, and what it makes of them, is not known here.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::linked::Fault;
use crate::veiled::Rest;

mod joined;
mod marks;
mod reading;
mod whole;

pub use joined::{MOST_ONES, One, joined};
pub use marks::Marks;
pub use reading::{Begun, Look, Part, Reading, Since};
pub use whole::{print_of, turned};

/// In bytes, with its secrets covered or not.
pub const LONGEST_PART: usize = 900_000;
pub const LARGEST: u64 = 256 * 1024 * 1024;

/// Where a file may be cut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cut {
    Nowhere,
    /// At the end of any line.
    Lines,
    /// After a line that says only these words.
    At(String),
}

/// How far a file was read. Nothing of what it says can be told from it without the key of its seal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    /// Read with another one, it says nothing of where this one may stop.
    cut: Cut,
    /// Told apart from another seal, whose numbers are not those of what was given.
    seal: String,
    /// All before here was given, and nothing written later changes where it ends.
    closed: u64,
    print: String,
    /// Where its covering can be taken up, when no secret was open there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rest: Option<Rest>,
    /// What was given past it though nothing closed it, by its length and its print.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    open: Option<(u64, String)>,
    /// How long the file was, and of when, once there was nothing more to give, so it is not read again to know it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    whole: Option<(u64, i64)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// The folder is not here.
    NoPlace,
    /// A link lies on the way to it.
    Linked,
    /// In the cloud and not brought down.
    Away,
    Gone,
    NotText,
    /// Something that may not be cut is longer than a part.
    TooLong,
    TooBig,
    /// It changed while it was read.
    Changed,
    /// What came back for it cannot be taken.
    Bad,
    Fault(Fault),
}

impl From<Fault> for Why {
    fn from(why: Fault) -> Self {
        Self::Fault(why)
    }
}

impl From<std::io::Error> for Why {
    fn from(why: std::io::Error) -> Self {
        Self::Fault(why.into())
    }
}

fn hexed(bytes: &[u8]) -> String {
    bytes.iter().map(|one| format!("{one:02x}")).collect()
}

fn named(home: &Path, at: &Path) -> PathBuf {
    use sha2::Digest;
    let name = sha2::Sha256::digest(crate::linked::path_key(at).as_bytes());
    home.join(format!("{}.json", hexed(&name)))
}

#[cfg(test)]
#[path = "shaping_test.rs"]
mod tests;
