//! A file opened for a plugin, or for where it sends it. Its words are covered, but for what the person lets it read.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use tisty_core::api::sharing::veiled::{Seal, Stopped, VeilKey};
use tisty_plugin::calls::files::{FileContent, FileForm, FilesRead};
use tisty_plugin::calls::scripts::SCRIPTS_AT_MOST;
use tisty_plugin::calls::secrets::PASS;
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Maybe, Refused};
use tisty_plugin::placed::Placed;

use super::attached::kept_in;
use super::picture;
use super::places::{in_a_place, place_of, private_of, to_read};
use super::shaping::{BYTES_AT_MOST, Given, given};
use crate::plugins::asking::called::Called;
use crate::plugins::asking::passing::Reading;
use crate::plugins::kept::passing::{Holding, Source, SourceKind, Toward, Word};
use crate::plugins::kept::placed;
use crate::plugins::kept::placed::reading::{Unasked, about, taken};
use crate::plugins::kept::placed::standing::Here;

const TEXT_AT_MOST: u64 = 32 * 1024 * 1024;
/// Turned into rows or values it takes many times its size.
const SHAPED_AT_MOST: u64 = 8 * 1024 * 1024;
/// Past this a file is read alone: the veil holds it several times over.
const HEAVY: usize = 4 * 1024 * 1024;
const LOOKS_EVERY: Duration = Duration::from_millis(20);

/// A file on its way out for a plugin: what the plugin itself would be given and no more, its keys always covered.
pub struct Leaving {
    pub name: String,
    pub bytes: Vec<u8>,
    pub veiled: u32,
}

pub fn to_send(asked: &Called<'_>, of: &Thing) -> Result<Leaving, Fault> {
    let args = FilesRead {
        of: of.clone(),
        form: FileForm::Bytes,
        after: Maybe(None),
    };
    let Opened { given, name, .. } = opened(asked, &args, Goes::Away)?;
    let FileContent::Bytes { bytes } = given.content else {
        return Err(Refused::Failed.into());
    };
    Ok(Leaving {
        name,
        bytes: STANDARD.decode(bytes).map_err(|_| Refused::Failed)?,
        veiled: count(given.veiled),
    })
}

/// Whether the plugin would be given that file now. Nothing of it is read.
pub fn still_given(asked: &Called<'_>, of: &Thing) -> Result<(), Fault> {
    let Thing::Attached {
        attached,
        version: None,
    } = of
    else {
        let (named, _) = place_of(of)?;
        to_read(asked, named)?;
        return Ok(());
    };
    let session = tauri::Manager::state::<Mutex<crate::Session>>(asked.app);
    kept_in(asked, &session).given(attached)
}

pub fn count(veiled: usize) -> u32 {
    u32::try_from(veiled).unwrap_or(u32::MAX)
}

pub struct Opened {
    pub name: String,
    pub given: Given,
    pub print: String,
}

/// Whom a file is read for.
#[derive(Clone, Copy)]
pub enum Goes {
    ToThePlugin,
    /// To a site. Its yes was to be read, and none was asked for this, so it goes covered whatever was said.
    Away,
}

pub fn opened(asked: &Called<'_>, args: &FilesRead, goes: Goes) -> Result<Opened, Fault> {
    let most = match args.form {
        FileForm::Bytes => BYTES_AT_MOST,
        FileForm::Preview => picture::AT_MOST,
        FileForm::Table | FileForm::Data | FileForm::Events => SHAPED_AT_MOST,
        _ => TEXT_AT_MOST,
    };
    let key = VeilKey::here(&private_of(asked)).map_err(|_| Refused::Failed)?;
    match &args.of {
        Thing::Attached {
            attached,
            version: None,
        } => {
            let session = tauri::Manager::state::<Mutex<crate::Session>>(asked.app);
            let about = format!("{}\0\0{}", asked.pass.id(), attached.as_str());
            kept_in(asked, &session).read(attached, args.form, most, |name, bytes| {
                let from = Source {
                    toward: Toward::Read,
                    place: ATTACHED.to_owned(),
                    title: String::new(),
                    mark: String::new(),
                    kind: SourceKind::Attached,
                    stays: true,
                };
                shown(
                    asked,
                    args,
                    (name, bytes, name),
                    (&key, &about),
                    (&from, goes),
                )
            })
        }
        _ => {
            let (named, inside) = place_of(&args.of)?;
            let about = about(asked.pass.id(), named, inside.unwrap_or(""));
            Ok(in_a_place(asked, named, |here, place, unasked| {
                let (at, bytes) = taken(here, place, inside, most, unasked)?;
                let name = at.file_name().unwrap_or_default().to_string_lossy();
                let from = Source {
                    toward: Toward::Read,
                    place: crate::plugins::kept::passing::kept::source_of(named),
                    title: place.title.clone(),
                    mark: place.real.to_string_lossy().into_owned(),
                    kind: SourceKind::Folder,
                    stays: placed::stays(asked.app, asked.pass.id(), named),
                };
                let title = inside.unwrap_or(&name);
                shown(
                    asked,
                    args,
                    (&name, &bytes, title),
                    (&key, &about),
                    (&from, goes),
                )
            })?)
        }
    }
}

/// A script the plugin names by its file, for the person to read, and where it is. The plugin is told nothing of it.
pub fn script(asked: &Called<'_>, of: &Thing) -> Result<(String, PathBuf), Refused> {
    let (named, inside) = place_of(of)?;
    in_a_place(asked, named, |here, place, unasked| {
        script_in(here, place, inside, unasked)
    })
}

fn script_in(
    here: &Here<'_>,
    place: &Placed,
    inside: Option<&str>,
    unasked: Unasked<'_>,
) -> Result<(String, PathBuf), Refused> {
    let (at, bytes) = taken(here, place, inside, SCRIPTS_AT_MOST as u64, unasked)?;
    let said = String::from_utf8(bytes).map_err(|_| Refused::Unfit)?;
    // Tisty puts the mark some programs begin a file with back where it is needed.
    let bare = said.strip_prefix('\u{feff}').unwrap_or(&said).to_owned();
    Ok((bare, at))
}

/// Each plugin and each file, by `about`, have marks and prints of their own, so neither says what two of them share.
fn shown(
    asked: &Called<'_>,
    args: &FilesRead,
    (name, bytes, title): (&str, &[u8], &str),
    (key, about): (&VeilKey, &str),
    (from, goes): (&Source, Goes),
) -> Result<Opened, Refused> {
    let print = key.print(about, bytes);
    let after = args.after.0.as_ref().map(|one| one.as_str());
    // What goes on with one given as it is has no place in the same one covered.
    let open = format!("{print}{OPEN}");
    let went_open = after.is_some_and(|after| after.ends_with(OPEN));
    let covered = {
        let after = after.filter(|_| !went_open);
        let seals = |nth: usize| match nth {
            0 => key.seal(about),
            _ => key.seal(format!("{about}\0{nth}")),
        };
        one(asked, args.form, bytes, || {
            given(name, bytes, args.form, after, &print, &seals, asked.stopped)
        })?
    };
    let word = match covered.veiled {
        0 => Word::Covered,
        _ => {
            let holding = Holding {
                about: format!("{about}\0{print}"),
                title: title.to_owned(),
                found: covered.found.clone(),
                keys: Default::default(),
            };
            match goes {
                Goes::ToThePlugin => {
                    let said =
                        crate::plugins::asking::passing::said_of(reading(asked), &[holding], from)?;
                    said.first().copied().unwrap_or(Word::Covered)
                }
                Goes::Away
                    if crate::plugins::asking::passing::left_out(
                        &reading(asked),
                        &holding,
                        from,
                    ) =>
                {
                    Word::LeftOut
                }
                Goes::Away => Word::Covered,
            }
        }
    };
    let opened = |given| Opened {
        name: name.to_owned(),
        given,
        print: print.clone(),
    };
    match word {
        Word::LeftOut => Err(Refused::Declined),
        Word::Covered if went_open => Err(Refused::Changed),
        Word::Covered => Ok(opened(covered)),
        Word::AsIs => {
            let bare = one(asked, args.form, bytes, || {
                given(
                    name,
                    bytes,
                    args.form,
                    after,
                    &open,
                    &|_| Seal::open(),
                    asked.stopped,
                )
            })?;
            Ok(opened(bare))
        }
    }
}

fn reading<'a>(asked: &Called<'a>) -> Reading<'a> {
    Reading {
        app: asked.app,
        who: asked.pass.who(),
        print: asked.pass.print(),
        passes: asked.pass.holds(PASS),
        page: asked.page,
        stopped: asked.stopped,
        asking: asked.asking,
    }
}

/// At the end of what says where to go on, in one given as it is.
pub(super) const OPEN: char = '*';

const ATTACHED: &str = "attached";

fn one<T>(
    asked: &Called<'_>,
    form: FileForm,
    bytes: &[u8],
    make: impl FnOnce() -> Result<T, Refused>,
) -> Result<T, Refused> {
    static ONE_HEAVY: Mutex<()> = Mutex::new(());
    // What opens into another form takes many times its size, however small it is.
    let opens = !matches!(form, FileForm::Text | FileForm::Bytes);
    let _alone = (opens || bytes.len() > HEAVY)
        .then(|| alone(&ONE_HEAVY, asked.stopped))
        .transpose()?;
    if (asked.stopped)() {
        return Err(Refused::Cancelled);
    }
    make()
}

/// Its turn among those read one at a time, for as long as whoever asked still waits.
fn alone<'a>(turn: &'a Mutex<()>, stopped: Stopped<'_>) -> Result<MutexGuard<'a, ()>, Refused> {
    loop {
        match turn.try_lock() {
            Ok(mine) => return Ok(mine),
            Err(TryLockError::Poisoned(mine)) => return Ok(mine.into_inner()),
            Err(TryLockError::WouldBlock) if stopped() => return Err(Refused::Cancelled),
            Err(TryLockError::WouldBlock) => std::thread::sleep(LOOKS_EVERY),
        }
    }
}

#[cfg(test)]
#[path = "opening_test.rs"]
mod tests;
