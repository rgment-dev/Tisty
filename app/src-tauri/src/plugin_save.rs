use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use tauri_plugin_dialog::DialogExt;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::{Answer as Said, Answered, SaveKind};

use crate::plugins::kept::approved::Approved;
use crate::{Answer, Refusal};

pub const PERMISSION: &str = "ui.save";
const LARGEST: usize = 32 << 20;
const LONGEST_NAME: usize = 120;

static ASKING: AtomicBool = AtomicBool::new(false);

struct Alone;

impl Alone {
    fn now() -> Option<Self> {
        (!ASKING.swap(true, Ordering::SeqCst)).then(|| Self)
    }
}

impl Drop for Alone {
    fn drop(&mut self) {
        ASKING.store(false, Ordering::SeqCst);
    }
}

fn named(said: &str, kind: SaveKind) -> String {
    let plain: String = said
        .chars()
        .filter(|one| {
            !one.is_control()
                && !matches!(one, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
                && !tisty_plugin::manifest::hidden_or_reordering(*one)
        })
        .take(LONGEST_NAME)
        .collect();
    let plain = plain.trim_matches(|one: char| one == '.' || one.is_whitespace());
    let ending = kind.ending();
    match plain.is_empty() {
        true => format!("Tisty.{ending}"),
        false => format!("{plain}.{ending}"),
    }
}

fn ends_in(at: &Path, kind: SaveKind) -> bool {
    at.extension()
        .and_then(|one| one.to_str())
        .is_some_and(|one| {
            one.eq_ignore_ascii_case(kind.ending())
                || (kind == SaveKind::Jpg && one.eq_ignore_ascii_case("jpeg"))
        })
}

fn written(at: PathBuf, kind: SaveKind, bytes: &[u8]) -> std::io::Result<()> {
    if ends_in(&at, kind) {
        return std::fs::write(at, bytes);
    }
    let mut whole = at.into_os_string();
    whole.push(format!(".{}", kind.ending()));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(whole)?
        .write_all(bytes)
}

fn may_save(approved: &Approved, id: &str) -> Answer<()> {
    approved
        .record(id)
        .filter(|record| holds(record, PERMISSION))
        .map(|_| ())
        .ok_or_else(|| Refusal::of("stopped"))
}

#[tauri::command(async)]
pub fn plugin_save(
    window: tauri::WebviewWindow,
    approved: tauri::State<'_, Approved>,
    id: String,
    name: String,
    kind: SaveKind,
    bytes: Vec<u8>,
) -> Answer<Answered> {
    may_save(&approved, &id)?;
    if bytes.len() > LARGEST {
        return Err(Refusal::of("too-big"));
    }
    ask(&window, &approved, &id, &name, kind, &bytes)
}

/// A file as the plugin made it, in base64 when it is not words, or the table to write it from.
#[cfg(tisty_flag = "plugin_api_next")]
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Made {
    Text(String),
    Bytes(String),
    Table(String),
}

#[cfg(tisty_flag = "plugin_api_next")]
impl Made {
    fn judged(self, kind: SaveKind) -> Answer<Vec<u8>> {
        use base64::Engine;
        use tisty_plugin::carries::{Amiss, settled};
        let bytes = match self {
            Self::Text(text) => text.into_bytes(),
            Self::Table(said) => return tabled(kind, &said),
            Self::Bytes(said) => base64::engine::general_purpose::STANDARD
                .decode(said)
                .map_err(|_| Refusal::of("invalid"))?,
        };
        let bytes = settled(kind, bytes).map_err(|why| match why {
            Amiss::OtherKind => Refusal::about("saveOtherKind", kind.ending()),
            Amiss::Runs => Refusal::of("saveRuns"),
            Amiss::Holds(name) => Refusal::about("saveHolds", tisty_core::text::title_said(&name)),
            Amiss::Brings(what) => {
                Refusal::about("saveBrings", tisty_core::text::title_said(&what))
            }
            Amiss::TooBig => Refusal::of("too-big"),
        })?;
        match bytes.len() > LARGEST {
            true => Err(Refusal::of("too-big")),
            false => Ok(bytes),
        }
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
fn tabled(kind: SaveKind, said: &str) -> Answer<Vec<u8>> {
    use tisty_plugin::tables::{Odd, Table, workbook};
    let write = match kind {
        SaveKind::Xlsx => workbook::written,
        _ => return Err(Refusal::of("invalid")),
    };
    let table = Table::read(said).map_err(|why| match why {
        Odd::TooBig => Refusal::of("too-big"),
        Odd::Invalid(at) => Refusal::about("invalid", at),
    })?;
    write(&table).ok_or_else(|| Refusal::of("unwritable"))
}

#[cfg(tisty_flag = "plugin_api_next")]
#[tauri::command(async)]
pub fn plugin_save_made(
    window: tauri::WebviewWindow,
    approved: tauri::State<'_, Approved>,
    id: String,
    name: String,
    kind: SaveKind,
    made: Made,
) -> Answer<Answered> {
    may_save(&approved, &id)?;
    let bytes = made.judged(kind)?;
    ask(&window, &approved, &id, &name, kind, &bytes)
}

fn ask(
    window: &tauri::WebviewWindow,
    approved: &Approved,
    id: &str,
    name: &str,
    kind: SaveKind,
    bytes: &[u8],
) -> Answer<Answered> {
    let _alone = Alone::now().ok_or_else(|| Refusal::of("busy"))?;
    let ending = kind.ending();
    let dialog = window.dialog().file().set_parent(window);
    #[cfg(tisty_flag = "plugin_api_next")]
    let dialog = dialog.set_title(whose(window, approved, id)?);
    let chosen = dialog
        .set_file_name(named(name, kind))
        .add_filter(ending.to_uppercase(), &[ending])
        .blocking_save_file();
    let Some(at) = chosen.and_then(|at| at.into_path().ok()) else {
        return Ok(Answered {
            answer: Said::Declined,
        });
    };
    may_save(approved, id)?;
    written(at, kind, bytes).map_err(|_| Refusal::of("unwritable"))?;
    Ok(Answered { answer: Said::Done })
}

#[cfg(tisty_flag = "plugin_api_next")]
fn whose(window: &tauri::WebviewWindow, approved: &Approved, id: &str) -> Answer<String> {
    use tauri::Manager;
    let record = approved.record(id).ok_or_else(|| Refusal::of("stopped"))?;
    let lang = crate::viewing::lang_of(window.app_handle());
    let name = tisty_core::text::title_said(&record.name);
    Ok(crate::native::with(lang, "pluginSaves", &[("name", &name)]))
}

#[cfg(test)]
#[path = "plugin_save_test.rs"]
mod tests;
