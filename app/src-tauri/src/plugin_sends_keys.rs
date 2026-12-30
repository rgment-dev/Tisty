use std::collections::BTreeMap;

use serde::Serialize;
use tisty_core::api::sharing::veiled;

// Of a name, which may be as long as whoever wrote it wanted.
const LONGEST: usize = 80;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Key {
    /// Where it is, or none in what has no lines.
    pub line: Option<usize>,
    pub named: String,
}

/// The first key of each line that seems to hold one, in the order they come.
pub fn told(bytes: &[u8]) -> BTreeMap<usize, String> {
    let mut keys = BTreeMap::new();
    for one in veiled::told(bytes) {
        keys.entry(one.line)
            .or_insert_with(|| one.named.chars().take(LONGEST).collect());
    }
    keys
}
