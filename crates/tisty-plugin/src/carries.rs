//! Whether a file a plugin made is of the kind it says, and brings nothing that runs. What is not known to be still is
//! refused, inside a container too: the lists only grow.

use std::collections::BTreeMap;
use std::io::{Cursor, Write};

use serde::de::IgnoredAny;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::archive::{self, Limits};
use crate::calls::SaveKind;
use crate::closed::{self, Shut};
use crate::manifest::hidden_or_reordering;
use crate::package::names_a_device;

mod markup;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Amiss {
    /// It is not a file of that kind, or not one Tisty can look into.
    OtherKind,
    /// Something in it would run.
    Runs,
    /// It brings this inside, which something could run.
    Holds(String),
    /// It would bring this from outside as it opens.
    Brings(String),
    TooBig,
}

const INSIDE: Limits = Limits {
    packed_bytes: 32 << 20,
    files: 2_000,
    file_bytes: 32 << 20,
    total_bytes: 128 << 20,
    ratio: 100,
};

const ZIP: &[u8] = b"PK\x03\x04";
const WORDS: &[&str] = &[
    "txt", "md", "markdown", "csv", "tsv", "json", "jsonl", "geojson", "css", "ics", "vcf", "yaml",
    "yml", "toml", "log", "tex", "bib", "srt", "vtt",
];
/// What a program opens with nothing of Tisty before it.
const MARKED_UP: &[&str] = &["xml", "opml", "gpx"];
/// Where Tisty says what it may ask for.
const PAGES: &[&str] = &["html", "htm"];
/// Where a file says what it is, and how.
type Mark = (usize, &'static [u8]);
/// All that each kind says, since a program may hold some of those words further on.
const MARKS: &[(&[&str], &[Mark])] = &[
    (&["png"], &[(0, b"\x89PNG\r\n\x1a\n")]),
    (&["jpg", "jpeg"], &[(0, b"\xff\xd8\xff")]),
    (&["gif"], &[(0, b"GIF8")]),
    (&["webp"], &[(0, b"RIFF"), (8, b"WEBP")]),
    (
        &["avif", "m4a", "m4v", "mp4", "mov"],
        &[(0, b"\0"), (4, b"ftyp")],
    ),
    (&["ico"], &[(0, b"\0\0\x01\0")]),
    (&["pdf"], &[(0, b"%PDF-")]),
    (&["mp3"], &[(0, b"ID3")]),
    (&["mp3"], &[(0, b"\xff\xfb")]),
    (&["ogg", "oga", "opus"], &[(0, b"OggS")]),
    (&["wav"], &[(0, b"RIFF"), (8, b"WAVE")]),
    (&["flac"], &[(0, b"fLaC")]),
    (&["webm"], &[(0, b"\x1a\x45\xdf\xa3")]),
    (&["woff"], &[(0, b"wOFF")]),
    (&["woff2"], &[(0, b"wOF2")]),
    (&["ttf"], &[(0, b"\0\x01\0\0")]),
    (&["otf"], &[(0, b"OTTO")]),
];

/// Read before anything else in the page, so no later word of it can loosen it.
const STILL: &str = "<!doctype html><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline' data:; img-src data:; font-src data:; media-src data:; base-uri 'none'; form-action 'none'\">\n";

/// The bytes to write, once they were judged.
pub fn settled(kind: SaveKind, bytes: Vec<u8>) -> Result<Vec<u8>, Amiss> {
    match kind {
        SaveKind::Csv | SaveKind::Txt | SaveKind::Md => {
            words(&bytes)?;
        }
        SaveKind::Json => {
            words(&bytes)?;
            serde_json::from_slice::<IgnoredAny>(&bytes).map_err(|_| Amiss::OtherKind)?;
        }
        SaveKind::Ics => calendar(words(&bytes)?)?,
        SaveKind::Svg => marked_up(words(&bytes)?, "svg")?,
        SaveKind::Opml => marked_up(words(&bytes)?, "opml")?,
        SaveKind::Html => return page(words(&bytes)?).map(String::into_bytes),
        SaveKind::Png | SaveKind::Jpg | SaveKind::Gif | SaveKind::Webp => {
            if !marked(kind.ending(), &bytes) {
                return Err(Amiss::OtherKind);
            }
        }
        SaveKind::Zip => return container(bytes),
        // Tisty writes it, and takes none already written.
        SaveKind::Xlsx => return Err(Amiss::OtherKind),
    }
    Ok(bytes)
}

fn words(bytes: &[u8]) -> Result<&str, Amiss> {
    std::str::from_utf8(bytes)
        .ok()
        .filter(|text| {
            !text
                .bytes()
                .any(|one| one < b' ' && !matches!(one, b'\t' | b'\n' | b'\r' | b'\x0c'))
        })
        .ok_or(Amiss::OtherKind)
}

fn marked(ending: &str, bytes: &[u8]) -> bool {
    MARKS.iter().any(|(endings, marks)| {
        let said = |(at, mark): &(usize, &[u8])| {
            bytes.get(*at..).is_some_and(|rest| rest.starts_with(mark))
        };
        endings.contains(&ending) && marks.iter().all(said)
    })
}

fn marked_up(text: &str, root: &str) -> Result<(), Amiss> {
    if markup::root(text) != Some(root) {
        return Err(Amiss::OtherKind);
    }
    still(text)
}

fn still(text: &str) -> Result<(), Amiss> {
    match markup::runs(text) {
        true => Err(Amiss::Runs),
        false => Ok(()),
    }
}

fn page(text: &str) -> Result<String, Amiss> {
    if !markup::any(text, |_| true) {
        return Err(Amiss::OtherKind);
    }
    still(text)?;
    if markup::is_in_other_letters(text) {
        return Err(Amiss::OtherKind);
    }
    if let Some(what) = markup::brings(text) {
        return Err(Amiss::Brings(what));
    }
    Ok(format!("{STILL}{}", text.trim_start_matches('\u{feff}')))
}

fn calendar(text: &str) -> Result<(), Amiss> {
    let whole = text.trim_start_matches('\u{feff}').trim();
    let unfolded = unfolded(whole);
    if !unfolded.starts_with("BEGIN:VCALENDAR\n") || !unfolded.ends_with("\nEND:VCALENDAR") {
        return Err(Amiss::OtherKind);
    }
    match rings_a_program(&unfolded) {
        true => Err(Amiss::Runs),
        false => Ok(()),
    }
}

fn unfolded(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace("\n ", "")
        .replace("\n\t", "")
        .to_ascii_uppercase()
}

// An alarm of the first calendars could open a program.
fn rings_a_program(unfolded: &str) -> bool {
    unfolded.lines().any(|line| {
        let said = line.rsplit_once(':').map_or("", |(_, said)| said.trim());
        line.starts_with("PALARM") || (line.starts_with("ACTION") && said == "PROCEDURE")
    })
}

fn container(bytes: Vec<u8>) -> Result<Vec<u8>, Amiss> {
    if !bytes.starts_with(ZIP) {
        return Err(Amiss::OtherKind);
    }
    let held = archive::contents(&bytes, INSIDE).map_err(|why| match why {
        crate::Refusal::ArchiveTooBig(_) => Amiss::TooBig,
        _ => Amiss::OtherKind,
    })?;
    if let Some(name) = bad_folder(&bytes)? {
        return Err(Amiss::Holds(name));
    }
    let mut pages = BTreeMap::new();
    for (name, piece) in &held {
        let odd = || Amiss::Holds(name.clone());
        if !named_plainly(name) || runs_by_name(name) {
            return Err(odd());
        }
        if PAGES.contains(&ending_of(name).unwrap_or_default().as_str()) {
            let page = words(piece).and_then(page).map_err(|_| odd())?;
            pages.insert(name.as_str(), page);
        } else if !is_still(name, piece) {
            return Err(odd());
        }
    }
    if pages.is_empty() {
        return Ok(bytes);
    }
    with_pages(&bytes, &pages).ok_or(Amiss::OtherKind)
}

/// The same files, with each page as Tisty leaves it.
fn with_pages(bytes: &[u8], pages: &BTreeMap<&str, String>) -> Option<Vec<u8>> {
    let mut from = ZipArchive::new(Cursor::new(bytes)).ok()?;
    let mut to = ZipWriter::new(Cursor::new(Vec::new()));
    for at in 0..from.len() {
        let entry = from.by_index_raw(at).ok()?;
        let name = entry.name().ok()?.into_owned();
        let Some(page) = pages.get(name.as_str()) else {
            to.raw_copy_file(entry).ok()?;
            continue;
        };
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .last_modified_time(entry.last_modified().unwrap_or_default());
        to.start_file(name, options).ok()?;
        to.write_all(page.as_bytes()).ok()?;
    }
    Some(to.finish().ok()?.into_inner())
}

fn ending_of(name: &str) -> Option<String> {
    let file = name.rsplit_once('/').map_or(name, |(_, file)| file);
    file.rsplit_once('.')
        .map(|(_, ending)| ending.to_ascii_lowercase())
}

// They hold nothing, so whoever takes the pieces out never says them, and whoever unpacks the file still makes them.
fn bad_folder(bytes: &[u8]) -> Result<Option<String>, Amiss> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| Amiss::OtherKind)?;
    for at in 0..archive.len() {
        let entry = archive.by_index_raw(at).map_err(|_| Amiss::OtherKind)?;
        if !entry.is_dir() {
            continue;
        }
        let name = entry.name().map_err(|_| Amiss::OtherKind)?;
        let empty = entry.size() == 0;
        if !empty || !named_plainly(name.strip_suffix('/').unwrap_or(&name)) {
            return Ok(Some(name.into_owned()));
        }
    }
    Ok(None)
}

// Only what runs: a name where keys are kept is no danger in what the person takes out.
fn runs_by_name(name: &str) -> bool {
    let mut parts = name.rsplit('/');
    let file = parts.next().unwrap_or_default();
    closed::file(file) == Some(Shut::Runs)
        || parts.any(|one| closed::folder(one) == Some(Shut::Runs))
}

// As it would land in a folder of any system, with nothing in it that shows otherwise than it is.
fn named_plainly(name: &str) -> bool {
    !name
        .chars()
        .any(|one| one.is_control() || "\\:*?\"<>|".contains(one) || hidden_or_reordering(one))
        && name.split('/').all(|part| {
            !matches!(part, "" | "." | "..") && !part.ends_with(['.', ' ']) && !names_a_device(part)
        })
}

fn is_still(name: &str, piece: &[u8]) -> bool {
    let Some(ending) = ending_of(name) else {
        // One that does not say its kind is opened by how it begins, and may be opened as a page.
        return words(piece).is_ok_and(|text| {
            let begins = text.trim_start_matches('\u{feff}').trim_start();
            !text.starts_with("#!") && !begins.starts_with('<')
        });
    };
    if MARKED_UP.contains(&ending.as_str()) {
        return words(piece).is_ok_and(|text| !markup::runs(text) && !markup::is_shown(text));
    }
    if WORDS.contains(&ending.as_str()) {
        return words(piece).is_ok_and(|text| match ending.as_str() {
            "ics" => !rings_a_program(&unfolded(text)),
            "css" => !markup::is_in_other_letters(text),
            _ => true,
        });
    }
    marked(&ending, piece)
}

#[cfg(test)]
#[path = "carries_test.rs"]
mod tests;
