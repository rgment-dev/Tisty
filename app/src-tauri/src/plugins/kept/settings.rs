use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde_json::{Map, Value};
use tisty_core::witness::{self, Fact, channel};
use tisty_plugin::settings::{Chosen, FOLDER, Here, Kind, Setting, secret_fits};

use crate::kept_choice;
use crate::plugins::kept::own::{gone, unread};
use crate::{Answer, Refusal};

static WRITING: Mutex<()> = Mutex::new(());

pub fn file(private: &Path, id: &str) -> PathBuf {
    private.join(FOLDER).join(format!("{id}.json"))
}

/// What the person chose for a plugin, and what they gave it to send, which goes first: it is what must not stay behind.
pub fn forget(private: &Path, id: &str) -> std::io::Result<()> {
    crate::plugins::kept::secrets::forget(private, id)?;
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let at = file(private, id);
    gone(&unread(&at))?;
    gone(&at)
}

/// What a setting of one plugin may name now.
#[derive(Debug, Clone, Default)]
pub struct Named {
    pub folders: Vec<String>,
    pub lists: Vec<String>,
}

impl Named {
    fn told<T>(&self, private: &Path, id: &str, tell: impl FnOnce(&Here<'_>) -> T) -> T {
        let saved = crate::plugins::kept::secrets::saved(private, id);
        tell(&Here {
            folders: &|one| self.folders.iter().any(|known| known == one),
            lists: &|one| self.lists.iter().any(|known| known == one),
            saved: &|setting, host| saved.get(setting).is_some_and(|given| given == host),
        })
    }
}

pub fn held_for(
    private: &Path,
    id: &str,
    settings: &[Setting],
    named: &Named,
) -> Map<String, Value> {
    let chosen: Chosen = kept_choice::read(&file(private, id)).unwrap_or_default();
    named.told(private, id, |here| chosen.held(settings, here))
}

pub fn set(
    private: &Path,
    id: &str,
    settings: &[Setting],
    named: &Named,
    setting: &str,
    value: Value,
) -> Answer<Map<String, Value>> {
    named.told(private, id, |here| {
        let mut held = None;
        kept_choice::changed(&file(private, id), &WRITING, |now: &mut Chosen| {
            if now.set(settings, setting, value, here) {
                held = Some(now.held(settings, here));
            }
        })
        .map_err(|_| Refusal::of("unwritable"))?;
        held.ok_or_else(|| Refusal::of("pluginSettingInvalid"))
    })
}

// Removed while the system asked, there is no one left to let go of it. One that only lost a permission keeps its own.
pub fn still_there(paths: &tisty_core::Paths, id: &str) -> Answer<()> {
    if tisty_plugin::approved::record(&paths.plugins(), id).is_some() {
        return Ok(());
    }
    let _ = crate::plugins::kept::secrets::forget(&paths.private(), id);
    Err(Refusal::of("gone"))
}

pub fn secret_set(
    private: &Path,
    id: &str,
    settings: &[Setting],
    setting: &str,
    value: Option<&str>,
) -> Answer<()> {
    let host = settings
        .iter()
        .find(|one| one.id == setting)
        .and_then(|one| match &one.kind {
            Kind::Secret { host } => Some(host),
            _ => None,
        })
        .ok_or_else(|| Refusal::of("pluginSettingInvalid"))?;
    let done = match value.map(str::trim) {
        None => crate::plugins::kept::secrets::let_go(private, id, setting),
        Some(said) if secret_fits(said) => {
            crate::plugins::kept::secrets::keep(private, id, setting, host, said)
        }
        Some(_) => return Err(Refusal::of("pluginSecretInvalid")),
    };
    done.map_err(|hitch| {
        witness::warn(
            channel::STORE,
            "the system would not keep, or let go of, what a plugin was given to send",
            &[("kind", Fact::Code(hitch.code()))],
        );
        Refusal::of("pluginSecretUnkept")
    })
}

#[cfg(test)]
#[path = "settings_test.rs"]
mod tests;
