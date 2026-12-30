//! What a plugin lists and reads of the places the person let it read. Every word that leaves here goes through the
//! veil first, whatever the form it is asked in.

use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Serialize;
use serde_json::{Value, json};
use tisty_core::api::sharing::veiled::{Hides, Seal, VeilKey, told, veiled, words};
use tisty_core::api::syncing::holes;
use tisty_plugin::calls::files::{
    FileContent, FileForm, FileRead, FilesList, FilesRead, PlaceKind, PlaceState,
};
use tisty_plugin::calls::things::{Inside, Thing};
use tisty_plugin::calls::{Cause, Fault, Listed, Refused};
use tisty_plugin::closed::{self, Shut};
use tisty_plugin::media;
use tisty_plugin::placed::Placed;

use crate::plugin_bridge::{json as said, lacks};
use crate::plugin_next::Asked;
use crate::plugin_placed;
use crate::plugin_placed::standing::{Here, on_this_computer, same};

const MOST_LISTED: usize = 500;
/// How much one call goes through before it hands back what it has, with where to go on.
const MOST_LOOKED: usize = 20_000;
const DEEPEST: usize = 32;
const TEXT_AT_MOST: u64 = 32 * 1024 * 1024;
const BYTES_AT_MOST: u64 = 20 * 1024 * 1024;
/// How long one part of a text is. The window takes 32 million characters, and one of these may be written as six.
const PART: usize = 5_000_000;
/// One letter in so many that is none, and it is no text.
const FEW: usize = 100;

fn place_of(of: &Thing) -> Result<(&str, Option<&str>), Refused> {
    match of {
        Thing::Place {
            place,
            file,
            version: None,
        } => Ok((place.as_str(), file.as_ref().map(Inside::as_str))),
        _ => Err(Refused::Unfit),
    }
}

/// Where a file or a folder of a place is, judged as it stands now: nothing below the place may be a link, and what
/// keeps passwords or keys, or is Tisty's, is shut though the place holds it.
fn reached(here: &Here<'_>, place: &Placed, inside: Option<&str>) -> Result<PathBuf, Refused> {
    let stood = here.stands(place);
    let root = match (stood.state, stood.real) {
        (PlaceState::Ready | PlaceState::Moved, Some(real)) => real,
        (PlaceState::Moved, None) => return Err(Refused::For(Cause::Link)),
        (PlaceState::Stopped, _) => return Err(Refused::NotRunning),
        (PlaceState::Barred, _) => return Err(Refused::Barred),
        _ => return Err(Refused::Missing),
    };
    let Some(inside) = inside else {
        return Ok(root);
    };
    if place.kind == PlaceKind::Files {
        return Err(Refused::Missing);
    }
    let at = inside.split('/').fold(root, |at, one| at.join(one));
    // A link below may lead into a distribution that is stopped, and one look there would start it.
    let tied = place.distro.as_ref().map(|one| one.id.as_str());
    match here.into(&at) {
        Ok(into) if into.map(|(one, _)| one.id.as_str()) == tied || into.is_none() => {}
        _ => return Err(Refused::For(Cause::Link)),
    }
    let real = at.canonicalize().map_err(|why| missed(&why))?;
    // Another way to write it, such as a short name of Windows, is refused as a link is: only one way is judged.
    if !same(&real, &at) {
        return Err(Refused::For(Cause::Link));
    }
    let kind = match real.is_dir() {
        true => PlaceKind::Folder,
        false => PlaceKind::Files,
    };
    match here.barred(&real, kind) {
        true => Err(Refused::Unfit),
        false => Ok(real),
    }
}

fn missed(why: &std::io::Error) -> Refused {
    match why.kind() {
        ErrorKind::PermissionDenied => Refused::Barred,
        _ => Refused::Missing,
    }
}

/// One file of a list. The window says its size, its date and its type in the person's language.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    of: Thing,
    name: String,
    media: &'static str,
    bytes: u64,
    changed_at: Option<String>,
}

fn card(place: &str, inside: Option<&str>, at: &Path) -> Option<Card> {
    let told = std::fs::symlink_metadata(at)
        .ok()
        .filter(std::fs::Metadata::is_file)?;
    let name = at.file_name()?.to_str()?.to_owned();
    let of = match inside {
        Some(file) => json!({ "place": place, "file": file }),
        None => json!({ "place": place }),
    };
    let changed = told.modified().ok();
    Some(Card {
        // One that cannot be named the way a plugin names it is not there for it.
        of: serde_json::from_value(of).ok()?,
        media: media::of(&name),
        bytes: told.len(),
        changed_at: changed
            .and_then(|at| jiff::Timestamp::try_from(at).ok())
            .map(|at| at.to_string()),
        name,
    })
}

struct Walk<'a> {
    here: &'a Here<'a>,
    place: &'a str,
    endings: Option<Vec<String>>,
    deep: bool,
    after: Vec<String>,
    /// Folders the system would ask the person about, only for looking into them.
    unasked: &'a dyn Fn(&Path) -> bool,
    stopped: &'a dyn Fn() -> bool,
    found: Vec<Card>,
    looked: usize,
    last: Vec<String>,
}

impl Walk<'_> {
    fn wanted(&self, name: &str) -> bool {
        let ending = name.rsplit_once('.').map(|(_, ending)| ending);
        self.endings.as_ref().is_none_or(|all| {
            ending.is_some_and(|ending| all.iter().any(|one| one.eq_ignore_ascii_case(ending)))
        })
    }

    /// Whether it ended before the end: the page is full, or it looked at enough.
    fn through(&mut self, folder: &Path, way: &mut Vec<String>) -> bool {
        let Ok(all) = std::fs::read_dir(folder) else {
            return false;
        };
        let mut names: Vec<String> = all
            .flatten()
            .filter_map(|one| one.file_name().into_string().ok())
            .collect();
        names.sort();
        for name in names {
            way.push(name);
            let full = self.one(folder, way);
            way.pop();
            if full {
                return true;
            }
        }
        false
    }

    fn one(&mut self, folder: &Path, way: &mut Vec<String>) -> bool {
        // Told already, unless the last one told is still below it.
        if way.as_slice() <= self.after.as_slice() && !self.after.starts_with(way) {
            return false;
        }
        if self.found.len() >= MOST_LISTED || self.looked >= MOST_LOOKED || (self.stopped)() {
            return true;
        }
        self.looked += 1;
        self.last.clone_from(way);
        let Some(name) = way.last().cloned() else {
            return false;
        };
        let at = folder.join(&name);
        let Ok(told) = std::fs::symlink_metadata(&at) else {
            return false;
        };
        if told.is_dir() {
            // A junction says it is a folder, and still leads elsewhere.
            let led = std::fs::read_link(&at).is_ok();
            let goes = self.deep && way.len() < DEEPEST && !led && !(self.unasked)(&at);
            return goes && !self.here.barred(&at, PlaceKind::Folder) && self.through(&at, way);
        }
        if told.is_file()
            && *way != self.after
            && self.wanted(&name)
            && closed::path(&at, false) != Some(Shut::Keys)
            && let Some(card) = card(self.place, Some(&way.join("/")), &at)
        {
            self.found.push(card);
        }
        false
    }
}

struct Wanted {
    endings: Option<Vec<String>>,
    deep: bool,
    after: Option<String>,
}

fn listed(
    here: &Here<'_>,
    place: &Placed,
    inside: Option<&str>,
    wanted: Wanted,
    unasked: &dyn Fn(&Path) -> bool,
    stopped: &dyn Fn() -> bool,
) -> Result<Listed<Card>, Refused> {
    let at = reached(here, place, inside)?;
    if !at.is_dir() {
        let one = card(&place.id, inside, &at).ok_or(Refused::Missing)?;
        return Ok(Listed::whole(vec![one]));
    }
    let mut walk = Walk {
        here,
        place: &place.id,
        endings: wanted.endings,
        deep: wanted.deep,
        after: match &wanted.after {
            Some(said) => way_of(said.strip_prefix('/').ok_or(Refused::Invalid)?),
            None => Vec::new(),
        },
        unasked,
        stopped,
        found: Vec::new(),
        looked: 0,
        last: Vec::new(),
    };
    let mut way = inside.map(way_of).unwrap_or_default();
    let more = walk.through(&at, &mut way);
    if stopped() {
        return Err(Refused::Cancelled);
    }
    let next = more.then(|| format!("/{}", walk.last.join("/")));
    Ok(Listed {
        items: walk.found,
        next,
    })
}

fn way_of(said: &str) -> Vec<String> {
    said.split('/').map(str::to_owned).collect()
}

pub fn list(asked: &Asked<'_>) -> Result<Value, Fault> {
    let args = tisty_plugin::calls::read::<FilesList>(asked.args)?;
    let (place, inside) = place_of(&args.of)?;
    let place = plugin_placed::to_read(asked.app, asked.label, asked.record, place)?;
    let endings = args.endings.0.map(|all| {
        let bare = |one: &str| one.trim_start_matches('.').to_owned();
        all.into_iter().map(|one| bare(one.as_str())).collect()
    });
    let wanted = Wanted {
        endings,
        deep: args.deep.0.unwrap_or(true),
        after: args.after.0.map(|one| one.into_string()),
    };
    let doors = lacks::Doors::here(&private_of(asked));
    let all = on_this_computer(|here| {
        let unasked = |at: &Path| doors.unasked(Some(&here.home), at).is_some();
        listed(here, &place, inside, wanted, &unasked, asked.stopped)
    });
    Ok(said(&all.ok_or(Refused::Failed)??)?)
}

fn private_of(asked: &Asked<'_>) -> PathBuf {
    use tauri::Manager;
    let session = asked.app.state::<std::sync::Mutex<crate::Session>>();
    crate::held(&session).paths.private()
}

/// The bytes of a file, through one handle. It is judged again once they are here: what was swapped in meanwhile, by
/// a link or by another file, is given to nobody.
fn taken(
    here: &Here<'_>,
    place: &Placed,
    inside: Option<&str>,
    most: u64,
) -> Result<(PathBuf, Vec<u8>), Refused> {
    let at = reached(here, place, inside)?;
    let told = std::fs::symlink_metadata(&at).map_err(|why| missed(&why))?;
    if !told.is_file() {
        return Err(Refused::Missing);
    }
    if told.len() > most {
        return Err(Refused::TooBig);
    }
    // Reading one a cloud left behind would bring it down, and nobody asked for that.
    if holes::a_hole(&at) {
        return Err(Refused::Behind);
    }
    let file = std::fs::File::open(&at).map_err(|why| missed(&why))?;
    let opened = file.metadata().map_err(|_| Refused::Missing)?;
    let mut bytes = Vec::new();
    file.take(most + 1)
        .read_to_end(&mut bytes)
        .map_err(|why| missed(&why))?;
    if bytes.len() as u64 > most {
        return Err(Refused::TooBig);
    }
    let again = reached(here, place, inside)?;
    let now = std::fs::symlink_metadata(&again).map_err(|_| Refused::Changed)?;
    let still = again == at
        && now.is_file()
        && opened.is_file()
        && now.len() == opened.len()
        && now.modified().ok() == opened.modified().ok();
    still.then_some((at, bytes)).ok_or(Refused::Changed)
}

/// A few letters that are none are a text with something broken in it, and the veil still looks at the rest.
fn is_text(text: &str) -> bool {
    let (mut all, mut none) = (0, 0);
    for one in text.chars() {
        all += 1;
        none += usize::from(matches!(one, '\0' | char::REPLACEMENT_CHARACTER));
    }
    none * FEW <= all
}

struct Given {
    content: FileContent,
    veiled: usize,
    unchecked: bool,
    next: Option<String>,
}

/// What a file says in that form. The whole of it goes through the veil each time, and is cut only then: a secret
/// that lies over the cut would show on both sides of it.
fn given(
    name: &str,
    bytes: &[u8],
    form: FileForm,
    after: Option<&str>,
    print: &str,
    seal: &Seal,
) -> Result<Given, Refused> {
    let text = words(bytes);
    let reads = is_text(&text);
    match form {
        FileForm::Text if reads => {
            let from = match after {
                Some(after) => went_on(after, print)?,
                None => 0,
            };
            let shown = veiled(&text, Hides::of(name), seal);
            let (part, next) = part(&shown.text, from)?;
            Ok(Given {
                content: FileContent::Text {
                    text: part.to_owned(),
                },
                veiled: shown.found.len(),
                unchecked: false,
                next: next.map(|at| format!("{at}.{print}")),
            })
        }
        FileForm::Bytes if after.is_none() => {
            let shown = reads.then(|| veiled(&text, Hides::of(name), seal));
            let hidden = shown.as_ref().map_or(0, |one| one.found.len());
            // With nothing to hide it goes as it is, to the last byte.
            let given = match &shown {
                Some(shown) if hidden > 0 => shown.text.as_bytes(),
                Some(_) => bytes,
                None if told(bytes).is_empty() => bytes,
                None => return Err(Refused::Unfit),
            };
            Ok(Given {
                content: FileContent::Bytes {
                    bytes: STANDARD.encode(given),
                },
                veiled: hidden,
                unchecked: !reads,
                next: None,
            })
        }
        FileForm::Bytes => Err(Refused::Invalid),
        _ => Err(Refused::Unfit),
    }
}

fn went_on(after: &str, print: &str) -> Result<usize, Refused> {
    let (at, then) = after.split_once('.').ok_or(Refused::Invalid)?;
    let at = at.parse().map_err(|_| Refused::Invalid)?;
    match then == print {
        true => Ok(at),
        false => Err(Refused::Changed),
    }
}

/// From there on, cut at the end of a line when there is one.
fn part(text: &str, from: usize) -> Result<(&str, Option<usize>), Refused> {
    let rest = text.get(from..).ok_or(Refused::Invalid)?;
    if rest.len() <= PART {
        return Ok((rest, None));
    }
    let most = rest.floor_char_boundary(PART);
    let cut = rest[..most].rfind('\n').map_or(most, |at| at + 1);
    Ok((&rest[..cut], Some(from + cut)))
}

pub fn read(asked: &Asked<'_>) -> Result<Value, Fault> {
    let args = tisty_plugin::calls::read::<FilesRead>(asked.args)?;
    let (place, inside) = place_of(&args.of)?;
    let place = plugin_placed::to_read(asked.app, asked.label, asked.record, place)?;
    let most = match args.form {
        FileForm::Bytes => BYTES_AT_MOST,
        _ => TEXT_AT_MOST,
    };
    let (at, bytes) =
        on_this_computer(|here| taken(here, &place, inside, most)).ok_or(Refused::Failed)??;
    if (asked.stopped)() {
        return Err(Refused::Cancelled.into());
    }
    let key = VeilKey::here(&private_of(asked)).map_err(|_| Refused::Failed)?;
    let print = key.print(&bytes);
    // Two plugins, or two files, never see the same mark over two secrets.
    let about = format!(
        "{}\0{}\0{}",
        asked.record.id,
        place.id,
        inside.unwrap_or("")
    );
    let name = at.file_name().unwrap_or_default().to_string_lossy();
    let after = args.after.0.as_ref().map(|one| one.as_str());
    let given = given(&name, &bytes, args.form, after, &print, &key.seal(about))?;
    Ok(said(&FileRead {
        of: args.of,
        content: given.content,
        print,
        veiled: u32::try_from(given.veiled).unwrap_or(u32::MAX),
        unchecked: given.unchecked,
        next: given.next,
    })?)
}

#[cfg(test)]
#[path = "plugin_files_test.rs"]
mod tests;
