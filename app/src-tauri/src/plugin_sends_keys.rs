use std::borrow::Cow;
use std::collections::BTreeMap;

use serde::Serialize;
use tisty_core::api::mcp::agent::secrets_in;

// The core reads line by line, and what is sent often comes on one: these part it as well.
const PARTS: &[u8] = b",;&{}[]\r";
// Of a name, which may be as long as whoever wrote it wanted.
const LONGEST: usize = 80;
const DER: &[u8] = b"0\x82";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Key {
    /// Where it is, or none in what has no lines.
    pub line: Option<usize>,
    pub named: String,
}

/// The first key of each line that seems to hold one, in the order they come.
pub fn told(bytes: &[u8]) -> BTreeMap<usize, String> {
    let mut words = plain(bytes);
    let mut keys = BTreeMap::new();
    let mut tell = |line: usize, named: String| {
        keys.entry(line)
            .or_insert_with(|| named.chars().take(LONGEST).collect());
    };
    // What opens like a sealed key is taken for one and read no further, so it is asked alone and then opened otherwise.
    if words.starts_with(DER) {
        for one in secrets_in(&words[..words.len().min(DER.len() + 3)]) {
            tell(one.line, one.named);
        }
        words.to_mut()[0] = b' ';
    }
    for one in secrets_in(&words) {
        tell(one.line, one.named);
    }
    if !words.iter().any(|byte| PARTS.contains(byte)) {
        return keys;
    }
    let parted: Vec<u8> = words
        .iter()
        .map(|byte| match PARTS.contains(byte) {
            true => b'\n',
            false => *byte,
        })
        .collect();
    let mut found = secrets_in(&parted).into_iter().peekable();
    let (mut line, mut part) = (1, 1);
    for (was, is) in words.iter().zip(&parted) {
        while let Some(one) = found.next_if(|one| one.line == part) {
            tell(line, one.named);
        }
        part += usize::from(*is == b'\n');
        line += usize::from(*was == b'\n');
    }
    keys
}

// Without the mark some programs open a text with, and with one byte for each letter that was written in two.
fn plain(bytes: &[u8]) -> Cow<'_, [u8]> {
    let marks: [&[u8]; 3] = [b"\xef\xbb\xbf", b"\xff\xfe", b"\xfe\xff"];
    let bytes = marks
        .iter()
        .find_map(|mark| bytes.strip_prefix(*mark))
        .unwrap_or(bytes);
    match bytes.contains(&0) {
        true => Cow::Owned(bytes.iter().copied().filter(|byte| *byte != 0).collect()),
        false => Cow::Borrowed(bytes),
    }
}
