use std::collections::{BTreeMap, BTreeSet};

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

// The detector ends a line at a return alone as well, and what is shown does not: how many of its lines are over by the
// end of each one shown.
fn ends(bytes: &[u8]) -> Vec<usize> {
    bytes
        .split_inclusive(|byte| *byte == b'\n')
        .scan(0, |over, line| {
            let ending = |byte: &u8| matches!(byte, b'\r' | b'\n');
            let long = line.iter().rposition(|byte| !ending(byte)).unwrap_or(0);
            *over += 1 + line[..long].iter().filter(|byte| **byte == b'\r').count();
            Some(*over)
        })
        .collect()
}

#[derive(Debug, Default)]
pub struct Told {
    /// The first key of each line that seems to open one, in the order they come.
    pub keys: BTreeMap<usize, String>,
    /// Every line that holds some of one.
    pub lines: BTreeSet<usize>,
}

pub fn told(bytes: &[u8]) -> Told {
    let mut keys = BTreeMap::new();
    let ends = ends(bytes);
    let shown = |line: usize| ends.partition_point(|end| *end < line) + 1;
    let veiled::Told { found, lines } = veiled::told_whole(bytes);
    for one in found {
        keys.entry(shown(one.line))
            .or_insert_with(|| one.named.chars().take(LONGEST).collect());
    }
    Told {
        keys,
        lines: lines.into_iter().map(shown).collect(),
    }
}
