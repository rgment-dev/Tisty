//! The pictures of the person's documents, made small and anew for a plugin to draw.

use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use tisty_core::api::syncing::holes;
use tisty_envelope::pictures;

use crate::answers::sharing::turned;
use crate::finding::where_it_lies;

pub const THUMB_LONGEST: u32 = 640;
const READ_AT_MOST: u64 = 40 * 1024 * 1024;
pub const SVG_AT_MOST: u64 = 1024 * 1024;
pub const AVIF_AT_MOST: u64 = 8 * 1024 * 1024;

// Made anew from its pixels, so only what it shows reaches the frame, never the file; a hole a cloud left is never fetched.
pub fn shrunk(id: &str, data: &Path, shared: Option<&Path>, longest: u32) -> Option<String> {
    let at = lies_here(id, data, shared)?;
    if std::fs::metadata(&at).ok()?.len() > READ_AT_MOST {
        return None;
    }
    let given = match ends_in_heic(id) {
        true => turned(&at)?,
        false => std::fs::read(&at).ok()?,
    };
    let made = pictures::shrunk(&given, longest).ok()?;
    Some(format!(
        "data:{};base64,{}",
        made.kind.said(),
        STANDARD.encode(made.bytes)
    ))
}

/// Where a file of a document lies, when this computer holds it whole.
pub fn lies_here(id: &str, data: &Path, shared: Option<&Path>) -> Option<PathBuf> {
    where_it_lies(id, data, shared).filter(|at| !holes::a_hole(at))
}

pub fn thumb(id: &str, data: &Path, shared: Option<&Path>) -> Option<String> {
    shrunk(id, data, shared, THUMB_LONGEST)
}

// Rust draws neither, so the file goes to Tisty's window, which draws it and hands on the pixels alone.
pub fn for_the_window(id: &str, data: &Path, shared: Option<&Path>) -> Option<String> {
    let kind = Path::new(id).extension()?.to_str()?.to_ascii_lowercase();
    let (mime, most) = match kind.as_str() {
        "svg" => ("image/svg+xml", SVG_AT_MOST),
        "avif" => ("image/avif", AVIF_AT_MOST),
        _ => return None,
    };
    let at = lies_here(id, data, shared)?;
    if std::fs::metadata(&at).ok()?.len() > most {
        return None;
    }
    let given = std::fs::read(&at).ok()?;
    Some(format!("data:{mime};base64,{}", STANDARD.encode(given)))
}

pub fn ends_in_heic(id: &str) -> bool {
    Path::new(id)
        .extension()
        .is_some_and(|one| one.eq_ignore_ascii_case("heic"))
}
