//! A small picture of a file, made anew from its pixels: only what it shows is given, never what else it carries.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use tisty_core::api::sharing::shaped::draws_too_much;
use tisty_envelope::pictures;
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::files::FileContent;

use crate::answers::carrying::Room;
use crate::answers::sharing::turned;
use crate::plugin_bridge::files::THUMB_LONGEST;

pub const AT_MOST: u64 = 40 * 1024 * 1024;
const SVG_AT_MOST: usize = 1024 * 1024;
const AVIF_AT_MOST: usize = 8 * 1024 * 1024;

pub fn of(name: &str, bytes: &[u8]) -> Result<FileContent, Refused> {
    let ending = name.rsplit_once('.').map(|(_, one)| one);
    let (media, most) = match ending.unwrap_or_default().to_ascii_lowercase().as_str() {
        "svg" => ("image/svg+xml", SVG_AT_MOST),
        "avif" => ("image/avif", AVIF_AT_MOST),
        "heic" => return small(&from_heic(bytes).ok_or(Refused::Unfit)?),
        _ => return small(bytes),
    };
    // Neither is drawn here: it goes to Tisty's window, which hands on the pixels alone.
    match bytes.len() > most || (media == "image/svg+xml" && draws_too_much(bytes, &pixels)) {
        true => Err(Refused::TooBig),
        false => Ok(FileContent::Preview {
            bytes: STANDARD.encode(bytes),
            media: media.to_owned(),
            width: 0,
            height: 0,
        }),
    }
}

fn pixels(written: &str) -> Option<u64> {
    pictures::pixels(&STANDARD.decode(written).ok()?)
}

fn small(bytes: &[u8]) -> Result<FileContent, Refused> {
    let made = pictures::shrunk(bytes, THUMB_LONGEST).map_err(|_| Refused::Unfit)?;
    Ok(FileContent::Preview {
        bytes: STANDARD.encode(&made.bytes),
        media: made.kind.said().to_owned(),
        width: made.width,
        height: made.height,
    })
}

// The system turns a file and not bytes, so it is given these ones and not what may lie there by now.
fn from_heic(bytes: &[u8]) -> Option<Vec<u8>> {
    let name = format!("tisty-picture-{}", ulid::Ulid::generate());
    let room = Room(std::env::temp_dir().join(name));
    std::fs::create_dir_all(&room.0).ok()?;
    let at = room.0.join("picture.heic");
    std::fs::write(&at, bytes).ok()?;
    turned(&at)
}
