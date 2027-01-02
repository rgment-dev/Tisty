use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::Arc;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::Serialize;

use super::keys::{Key, Told, told};
use crate::plugins::kept::plain::plain_to_see;

/// The question names this many keys of one thing, and counts the rest.
pub const KEYS_NAMED: usize = 20;

pub const PAGE_LINES: usize = 300;
pub const PAGE_BYTES: usize = 64 * 1024;
const HEX_PAGE: usize = 4 * 1024;
const HEX_ROW: usize = 16;
const PICTURE_AT_MOST: usize = 10 * 1024 * 1024;
// Of the bytes of a text, one in this many may be no UTF-8 and it is still read as one, each spelled out.
const BROKEN_IN: usize = 20;

struct Mark {
    label: &'static str,
    at: usize,
    starts: &'static [u8],
    endings: &'static [&'static str],
    picture: Option<&'static str>,
}

const fn mark(
    label: &'static str,
    at: usize,
    starts: &'static [u8],
    endings: &'static [&'static str],
) -> Mark {
    Mark {
        label,
        at,
        starts,
        endings,
        picture: None,
    }
}

const fn picture(
    label: &'static str,
    at: usize,
    starts: &'static [u8],
    endings: &'static [&'static str],
    mime: &'static str,
) -> Mark {
    Mark {
        label,
        at,
        starts,
        endings,
        picture: Some(mime),
    }
}

const MARKS: &[Mark] = &[
    picture("PNG", 0, b"\x89PNG\r\n\x1a\n", &["png"], "image/png"),
    picture("JPEG", 0, b"\xff\xd8\xff", &["jpg", "jpeg"], "image/jpeg"),
    picture("GIF", 0, b"GIF8", &["gif"], "image/gif"),
    picture("WebP", 8, b"WEBP", &["webp"], "image/webp"),
    mark("WAV", 8, b"WAVE", &["wav"]),
    mark("PDF", 0, b"%PDF-", &["pdf"]),
    mark(
        "ZIP",
        0,
        b"PK\x03\x04",
        &[
            "zip", "docx", "xlsx", "pptx", "odt", "ods", "odp", "epub", "jar",
        ],
    ),
    mark("7z", 0, b"7z\xbc\xaf\x27\x1c", &["7z"]),
    mark("GZIP", 0, b"\x1f\x8b", &["gz", "tgz"]),
    mark("SQLite", 0, b"SQLite format 3\0", &["sqlite", "db"]),
    mark(
        "MP4",
        4,
        b"ftyp",
        &["mp4", "m4a", "m4v", "mov", "heic", "avif"],
    ),
    mark("MP3", 0, b"ID3", &["mp3"]),
    mark("OGG", 0, b"OggS", &["ogg", "oga", "ogv", "opus"]),
    mark("WebM", 0, b"\x1a\x45\xdf\xa3", &["webm", "mkv"]),
    mark("EXE", 0, b"MZ", &["exe", "dll", "msi"]),
    mark("ELF", 0, b"\x7fELF", &["so", "elf"]),
];

const WORDS: &[&str] = &[
    "txt", "md", "csv", "tsv", "json", "jsonl", "toml", "yaml", "yml", "xml", "html", "css", "js",
    "ts", "py", "sh", "ps1", "svg", "ics", "log", "ini", "env",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Text,
    Picture,
    Bytes,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub line: usize,
    /// It goes on with a line that began on the page before.
    pub goes_on: bool,
    pub key: bool,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Piece {
    pub page: usize,
    pub of: usize,
    pub rows: Vec<Row>,
}

#[derive(Debug)]
struct Page {
    from: usize,
    line: usize,
    goes_on: bool,
}

/// What would leave, held still: nothing here reads it again from anywhere, and every byte of it can be shown.
#[derive(Debug)]
pub struct Seen {
    bytes: Arc<[u8]>,
    pub kind: Kind,
    /// What its first bytes say it is, or none when they say nothing known.
    pub label: Option<&'static str>,
    /// Its name says one thing and what it holds another.
    pub misnamed: bool,
    pub lines: usize,
    /// The first ones.
    pub keys: Vec<Key>,
    pub keys_in_all: usize,
    mime: Option<&'static str>,
    pages: Vec<Page>,
    veiled: BTreeSet<usize>,
}

impl Seen {
    pub fn of(name: &str, bytes: Arc<[u8]>) -> Self {
        let mark = MARKS.iter().find(|one| {
            bytes
                .get(one.at..)
                .is_some_and(|it| it.starts_with(one.starts))
        });
        let kind = match mark {
            Some(one) if one.picture.is_some() && bytes.len() <= PICTURE_AT_MOST => Kind::Picture,
            Some(_) => Kind::Bytes,
            None if reads_as_words(&bytes) => Kind::Text,
            None => Kind::Bytes,
        };
        Self::held(name, bytes, mark, kind)
    }

    /// What nobody takes for anything but words, whatever it begins with.
    pub fn words(bytes: Arc<[u8]>) -> Self {
        Self::held("", bytes, None, Kind::Text)
    }

    fn held(name: &str, bytes: Arc<[u8]>, mark: Option<&Mark>, kind: Kind) -> Self {
        let words = kind == Kind::Text;
        let pages = match words {
            true => paged(&bytes),
            false => (0..bytes.len().div_ceil(HEX_PAGE).max(1))
                .map(|n| Page {
                    from: n * HEX_PAGE,
                    line: n * HEX_PAGE / HEX_ROW + 1,
                    goes_on: false,
                })
                .collect(),
        };
        let Told { keys: all, lines } = told(&bytes);
        Self {
            keys: all
                .iter()
                .take(KEYS_NAMED)
                .map(|(line, named)| Key {
                    line: words.then_some(*line),
                    named: seen_plainly(named.as_bytes()),
                })
                .collect(),
            keys_in_all: all.len(),
            veiled: match words {
                true => veiled(&bytes, lines),
                false => BTreeSet::new(),
            },
            lines: match words {
                true => lines_of(&bytes),
                false => 0,
            },
            misnamed: misnamed(name, mark, kind),
            label: mark.map(|one| one.label),
            mime: mark.and_then(|one| one.picture),
            kind,
            pages,
            bytes,
        }
    }

    /// With no line covered: a veil over what runs would hide what it does.
    pub fn bare(mut self) -> Self {
        self.veiled.clear();
        self
    }

    pub fn weighs(&self) -> usize {
        self.bytes.len()
    }

    #[cfg(test)]
    pub fn pages(&self) -> usize {
        self.pages.len()
    }

    /// The beginning of a text, on one line, to tell it from another without opening it.
    pub fn begins(&self, most: usize) -> String {
        if self.kind != Kind::Text {
            return String::new();
        }
        let head = &self.bytes[..whole_char(&self.bytes, self.bytes.len().min(most * 4))];
        let said = String::from_utf8_lossy(head);
        let first = said
            .lines()
            .enumerate()
            .find(|(_, one)| !one.trim().is_empty());
        first
            .filter(|(n, _)| !self.veiled.contains(&(n + 1)))
            .map(|(_, one)| one.trim().chars().take(most).collect::<String>())
            .map(|one| seen_plainly(one.as_bytes()))
            .unwrap_or_default()
    }

    pub fn piece(&self, page: usize) -> Option<Piece> {
        let at = self.pages.get(page)?;
        let held = &self.bytes[self.reach(page)];
        let rows = match self.kind {
            Kind::Text => self.rows(at, held),
            Kind::Picture | Kind::Bytes => held
                .chunks(HEX_ROW)
                .enumerate()
                .map(|(n, row)| Row {
                    line: at.line + n,
                    goes_on: false,
                    key: false,
                    text: spelled(at.from + n * HEX_ROW, row),
                })
                .collect(),
        };
        Some(Piece {
            page,
            of: self.pages.len(),
            rows,
        })
    }

    /// The page where a line begins, or the last one when there are fewer.
    pub fn page_of(&self, line: usize) -> usize {
        let after = self.pages.partition_point(|one| one.line < line);
        match self.pages.get(after) {
            Some(one) if one.line == line && !one.goes_on => after,
            _ => after.saturating_sub(1),
        }
    }

    /// The first page past `after` that holds these words, going round to the beginning.
    pub fn found(&self, words: &str, after: Option<usize>) -> Option<usize> {
        let words = words.to_lowercase();
        if words.is_empty() {
            return None;
        }
        let from = after.map_or(0, |one| one + 1);
        let all = self.pages.len();
        (0..all)
            .map(|n| (from + n) % all)
            .find(|page| self.holds(*page, &words))
    }

    pub fn picture(&self) -> Option<String> {
        let mime = self.mime.filter(|_| self.kind == Kind::Picture)?;
        Some(format!(
            "data:{mime};base64,{}",
            BASE64_STANDARD.encode(&self.bytes)
        ))
    }

    fn reach(&self, page: usize) -> Range<usize> {
        let to = self
            .pages
            .get(page + 1)
            .map_or(self.bytes.len(), |next| next.from);
        self.pages[page].from..to
    }

    // What begins on this page and ends on the next counts on this one.
    fn holds(&self, page: usize, words: &str) -> bool {
        let Range { start, end } = self.reach(page);
        let low = |to: usize| String::from_utf8_lossy(&self.bytes[start..to]).to_lowercase();
        // A letter may weigh more as it is written than in lower case.
        let past = (end + words.len() * 4).min(self.bytes.len());
        low(past).find(words).is_some_and(|at| at < low(end).len())
    }

    fn rows(&self, at: &Page, held: &[u8]) -> Vec<Row> {
        held.split_inclusive(|byte| *byte == b'\n')
            .map(|row| match row.strip_suffix(b"\n") {
                Some(row) => row.strip_suffix(b"\r").unwrap_or(row),
                None => row,
            })
            .enumerate()
            .map(|(n, row)| Row {
                line: at.line + n,
                goes_on: n == 0 && at.goes_on,
                key: self.veiled.contains(&(at.line + n)),
                text: seen_plainly(row),
            })
            .collect()
    }
}

fn seen_plainly(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&plain_to_see(bytes)).into_owned()
}

fn reads_as_words(bytes: &[u8]) -> bool {
    let broken: usize = bytes.utf8_chunks().map(|one| one.invalid().len()).sum();
    !bytes.contains(&0) && broken * BROKEN_IN <= bytes.len()
}

fn misnamed(name: &str, mark: Option<&Mark>, kind: Kind) -> bool {
    let Some((_, ending)) = name.rsplit_once('.') else {
        return false;
    };
    let ending = ending.trim().to_lowercase();
    let is = |all: &[&str]| all.contains(&ending.as_str());
    match mark {
        Some(one) => !is(one.endings),
        None if kind == Kind::Text => MARKS.iter().any(|one| is(one.endings)),
        None => is(WORDS),
    }
}

fn lines_of(bytes: &[u8]) -> usize {
    let ended = bytes.iter().filter(|byte| **byte == b'\n').count();
    ended + usize::from(bytes.last().is_some_and(|byte| *byte != b'\n'))
}

// A private key goes on past the line that opens it, and only as far as what can be part of one. What a line ends with a
// slash goes on in the next.
fn veiled(bytes: &[u8], mut lines: BTreeSet<usize>) -> BTreeSet<usize> {
    if lines.is_empty() {
        return lines;
    }
    let (mut within, mut slashed) = (false, false);
    for (n, line) in bytes.split(|byte| *byte == b'\n').enumerate() {
        let line = String::from_utf8_lossy(line);
        let line = line.trim();
        if slashed {
            lines.insert(n + 1);
        }
        slashed = lines.contains(&(n + 1)) && line.ends_with('\\');
        if line.contains("-----BEGIN") && lines.contains(&(n + 1)) {
            within = !line.contains("-----END");
            continue;
        }
        within = within && part_of_a_key(line);
        if within && !line.is_empty() {
            lines.insert(n + 1);
        }
        within = within && !line.contains("-----END");
    }
    lines
}

fn part_of_a_key(line: &str) -> bool {
    let ends = line.starts_with("-----END") && line.ends_with("-----");
    let says = line.split_once(": ").is_some_and(|(name, _)| {
        name.bytes()
            .all(|one| one.is_ascii_alphanumeric() || one == b'-')
    });
    ends || says
        || line
            .bytes()
            .all(|one| one.is_ascii_alphanumeric() || matches!(one, b'+' | b'/' | b'='))
}

fn paged(bytes: &[u8]) -> Vec<Page> {
    let mut pages = vec![Page {
        from: 0,
        line: 1,
        goes_on: false,
    }];
    let (mut from, mut line) = (0, 1);
    loop {
        let to = end_of(bytes, from);
        if to >= bytes.len() {
            return pages;
        }
        line += bytes[from..to]
            .iter()
            .filter(|byte| **byte == b'\n')
            .count();
        from = to;
        pages.push(Page {
            from,
            line,
            goes_on: bytes[from - 1] != b'\n',
        });
    }
}

fn end_of(bytes: &[u8], from: usize) -> usize {
    let reach = bytes.len().min(from + PAGE_BYTES);
    let ends = bytes[from..reach]
        .iter()
        .enumerate()
        .filter(|(_, byte)| **byte == b'\n')
        .map(|(n, _)| from + n + 1);
    let (mut last, mut many) = (None, 0);
    for end in ends {
        (last, many) = (Some(end), many + 1);
        if many == PAGE_LINES {
            return end;
        }
    }
    match reach == bytes.len() {
        true => reach,
        // Nor between the two that end a line.
        false => last.unwrap_or_else(|| match &bytes[reach - 1..=reach] {
            b"\r\n" => reach - 1,
            _ => whole_char(bytes, reach),
        }),
    }
}

// Back to where a character begins, so none is cut in two; what is no UTF-8 is cut anywhere.
fn whole_char(bytes: &[u8], at: usize) -> usize {
    let goes_on = |at: usize| bytes.get(at).is_some_and(|byte| byte & 0xC0 == 0x80);
    (0..4)
        .filter_map(|back| at.checked_sub(back))
        .find(|at| !goes_on(*at))
        .filter(|cut| *cut > 0)
        .unwrap_or(at)
}

fn spelled(at: usize, row: &[u8]) -> String {
    let hex: Vec<String> = row.iter().map(|byte| format!("{byte:02X}")).collect();
    let words: String = row
        .iter()
        .map(|byte| match byte {
            0x20..=0x7E => char::from(*byte),
            _ => '·',
        })
        .collect();
    let wide = HEX_ROW * 3 - 1;
    format!("{at:08X}  {:<wide$}  {words}", hex.join(" "))
}

#[cfg(test)]
#[path = "seen_test.rs"]
mod tests;
