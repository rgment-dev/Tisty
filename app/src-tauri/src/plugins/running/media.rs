use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tauri::http::{Request, Response, StatusCode, header};
use tisty_core::api::documents::attach;
use tisty_core::api::syncing::holes;
use tokio::sync::Semaphore;

use tisty_envelope::pictures;

use crate::drawn;
use crate::platform::{Current, PluginFrames};
use crate::plugins::kept::pictures::{ends_in_heic, lies_here};
use crate::plugins::running::frame::Live;
use crate::{Session, held};

/// Outside the folder of every plugin, so what a page may only show is no script, no sheet and nothing to fetch.
pub const SEGMENT: &str = "@media";
/// Under a plugin's address, the page of Tisty's that plays one file and that the plugin may only put in a frame.
pub const PLAYER: &str = "@player";
/// Outside every plugin's address, the files those pages play.
pub const PLAYED_AT: &str = "@played";
/// What one answer carries of a sound or a film: the player asks for the next stretch by itself.
const STRETCH: u64 = 1024 * 1024;
const WHOLE_AT_MOST: u64 = PICTURE_AT_MOST;
/// The files read whole at once, so a page full of photos never holds them all in memory.
const AT_ONCE: usize = 4;
static READING: Semaphore = Semaphore::const_new(AT_ONCE);
// Apart, since one takes seconds and what only has to be read would wait behind it.
static DRAWING: Semaphore = Semaphore::const_new(AT_ONCE);
const PICTURE_AT_MOST: u64 = 40 * 1024 * 1024;

const PLAYED: &[(&str, &str)] = &[
    ("mp4", "video/mp4"),
    ("m4v", "video/mp4"),
    ("mov", "video/quicktime"),
    ("webm", "video/webm"),
    ("ogv", "video/ogg"),
    ("mp3", "audio/mpeg"),
    ("m4a", "audio/mp4"),
    ("wav", "audio/wav"),
    ("ogg", "audio/ogg"),
    ("oga", "audio/ogg"),
    ("aac", "audio/aac"),
    ("flac", "audio/flac"),
];

const PICTURES: &[(&str, &str)] = &[
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("avif", "image/avif"),
    ("bmp", "image/bmp"),
    ("svg", "image/svg+xml"),
    ("heic", "image/heic"),
];

// A picture that is opened as a page of its own, which no frame may do, would still run and ask for nothing.
const STILL: &str = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; sandbox";

fn kind_in(all: &[(&str, &'static str)], name: &Path) -> Option<&'static str> {
    let kind = name.extension()?.to_str()?.to_ascii_lowercase();
    all.iter()
        .find(|(ending, _)| *ending == kind)
        .map(|(_, mime)| *mime)
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Lent {
    src: String,
    framed: bool,
    wide: Option<u32>,
    tall: Option<u32>,
}

fn lent_to(live: &Live, plugin: &str, at: PathBuf, cache: &Path) -> Option<Lent> {
    let picture = kind_in(PICTURES, &at).is_some();
    if !picture && kind_in(PLAYED, &at).is_none() {
        return None;
    }
    if picture && std::fs::metadata(&at).ok()?.len() > PICTURE_AT_MOST {
        return None;
    }
    if ends_in_heic(at.to_str()?) && !drawn::draws_heic() {
        return None;
    }
    let across = picture.then(|| pictures::measured(&at)).flatten();
    let framed = !picture && Current.players_come_in_a_frame();
    let shown = Shown::new(at, cache);
    let src = if framed {
        format!("/{plugin}/{PLAYER}/{}", live.plays_framed(plugin, shown)?)
    } else {
        format!("/{SEGMENT}/{plugin}/{}", live.plays(plugin, shown)?)
    };
    Some(Lent {
        src,
        framed,
        wide: across.map(|(wide, _)| wide),
        tall: across.map(|(_, tall)| tall),
    })
}

/// Where the frames of that plugin show a picture or play a sound or a film of a document, from its own address. None
/// when it is not on this computer: what is only in the cloud comes down when the person opens it.
#[tauri::command(async)]
pub fn plugin_media(
    session: tauri::State<'_, Mutex<Session>>,
    live: tauri::State<'_, Live>,
    plugin: String,
    names: Vec<String>,
) -> Vec<Option<Lent>> {
    let (data, shared, cache) = {
        let session = held(&session);
        (
            session.paths.data().to_path_buf(),
            session.shared_now(),
            drawn::kept(&session),
        )
    };
    names
        .iter()
        .map(|name| {
            let at = Some(name)
                .filter(|name| attach::names_an_attachment(name))
                .and_then(|name| lies_here(name, &data, shared.as_deref()))?;
            lent_to(&live, &plugin, at, &cache)
        })
        .collect()
}

/// The first and the last byte asked for, or none when the file has no such bytes.
fn asked_for(range: Option<&str>, long: u64) -> Option<(u64, u64)> {
    let last = long.checked_sub(1)?;
    let (from, to) = match range {
        None => (0, last),
        Some(said) => {
            let (from, to) = said.strip_prefix("bytes=")?.split_once('-')?;
            match (from.is_empty(), to.is_empty()) {
                (true, _) => (long.saturating_sub(to.parse().ok()?), last),
                (false, true) => (from.parse().ok()?, last),
                (false, false) => (from.parse().ok()?, to.parse::<u64>().ok()?.min(last)),
            }
        }
    };
    (from <= to).then(|| (from, to.min(from.saturating_add(STRETCH - 1))))
}

fn read(at: &Path, from: u64, to: u64) -> std::io::Result<Vec<u8>> {
    let mut file = std::fs::File::open(at)?;
    file.seek(SeekFrom::Start(from))?;
    let mut said = Vec::new();
    file.take(to - from + 1).read_to_end(&mut said)?;
    Ok(said)
}

/// A file one plugin may show, and where a photo no page can draw is kept drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    at: PathBuf,
    cache: PathBuf,
}

impl Shown {
    pub fn new(at: PathBuf, cache: &Path) -> Self {
        Self {
            at,
            cache: cache.to_path_buf(),
        }
    }

    /// The page that plays this file from that address, with the engine's own controls and no script to run.
    pub fn player(&self, from: &str) -> Option<Response<Vec<u8>>> {
        let film = kind_in(PLAYED, &self.at)?.starts_with("video/");
        let (tag, preload) = if film {
            ("video", "metadata")
        } else {
            ("audio", "none")
        };
        let page = format!(
            r#"<!doctype html><meta charset="utf-8"><meta name="color-scheme" content="light dark"><style>html,body{{margin:0;height:100%;overflow:hidden}}{tag}{{display:block;width:100%;height:100%}}</style><{tag} controls playsinline preload="{preload}" src="{from}"></{tag}>"#
        );
        // WebKit draws no working controls in a frame held to no scripts, so what stops one here is that none is named.
        let policy = format!(
            "default-src 'none'; style-src 'unsafe-inline'; media-src {from}; form-action 'none'; base-uri 'none'; webrtc 'block'; sandbox allow-scripts"
        );
        answer("text/html; charset=utf-8")
            .header(header::CONTENT_SECURITY_POLICY, policy)
            .header(header::REFERRER_POLICY, "no-referrer")
            .body(page.into_bytes())
            .ok()
    }

    /// Where it waits its turn before it is read, if it does: a stretch is small and never does.
    pub fn waits(&self, request: &Request<Vec<u8>>) -> Option<&'static Semaphore> {
        if kind_in(PLAYED, &self.at).is_some() {
            return (!request.headers().contains_key(header::RANGE)).then_some(&READING);
        }
        let drawn = self.at.to_str().is_some_and(ends_in_heic);
        Some(if drawn { &DRAWING } else { &READING })
    }

    /// The file, for a page to show or play and no more: with no word of who may read it, a page never gets its bytes.
    pub fn lent(self, request: &Request<Vec<u8>>) -> Option<Response<Vec<u8>>> {
        // The system may have let go of it since: read now, it would come down with nobody asking.
        if holes::a_hole(&self.at) {
            return None;
        }
        match kind_in(PLAYED, &self.at) {
            Some(mime) => stretch(&self.at, mime, request),
            None => picture(self),
        }
    }
}

fn answer(mime: &str) -> tauri::http::response::Builder {
    Response::builder()
        .header(header::CONTENT_TYPE, mime)
        .header("X-Content-Type-Options", "nosniff")
        .header("Cross-Origin-Resource-Policy", "cross-origin")
        // Nothing of it stays in the engine once the plugin closes.
        .header(header::CACHE_CONTROL, "no-store")
}

// Read when the page comes to show it, away from the window: a file of the store never changes under its name.
fn picture(shown: Shown) -> Option<Response<Vec<u8>>> {
    let at = drawn::as_seen(shown.at, &shown.cache)?;
    let mime = kind_in(PICTURES, &at)?;
    answer(mime)
        .header(header::CONTENT_SECURITY_POLICY, STILL)
        .body(std::fs::read(&at).ok()?)
        .ok()
}

fn stretch(at: &Path, mime: &str, request: &Request<Vec<u8>>) -> Option<Response<Vec<u8>>> {
    let long = std::fs::metadata(at).ok()?.len();
    let range = request.headers().get(header::RANGE);
    let range = range.and_then(|one| one.to_str().ok());
    let Some((from, to)) = asked_for(range, long) else {
        return answer(mime)
            .status(StatusCode::RANGE_NOT_SATISFIABLE)
            .header(header::CONTENT_RANGE, format!("bytes */{long}"))
            .body(Vec::new())
            .ok();
    };
    // Only who asks for a stretch may be answered with one.
    let whole = range.is_none();
    if whole && long > WHOLE_AT_MOST {
        return None;
    }
    let to = if whole { long - 1 } else { to };
    let body = read(at, from, to).ok()?;
    let reply = answer(mime).header(header::ACCEPT_RANGES, "bytes");
    match whole {
        true => reply.status(StatusCode::OK),
        false => reply
            .status(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_RANGE, format!("bytes {from}-{to}/{long}")),
    }
    .body(body)
    .ok()
}

#[cfg(test)]
#[path = "media_test.rs"]
mod tests;
