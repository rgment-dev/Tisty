//! What the installer carries of Tisty's own plugins, and the name each plugin goes by in the person's language.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use tisty_plugin::approved;
use tisty_plugin::archive::LIMITS;
use tisty_plugin::bundled::OFFICIALS;
use tisty_plugin::locale::{self, Locales};
use tisty_plugin::manifest::Manifest;
use tisty_plugin::package::Package;
use tisty_plugin::record::Installed;

use crate::{Session, held};

// The officials the installer carries, each under `plugins/<id>/` among its resources.
pub const CARRIED: &str = "plugins";

pub fn read(folder: &Path, under: &str, into: &mut BTreeMap<String, Vec<u8>>) -> Option<()> {
    for entry in std::fs::read_dir(folder).ok()? {
        let entry = entry.ok()?;
        let name = entry.file_name().into_string().ok()?;
        let path = if under.is_empty() {
            name
        } else {
            format!("{under}/{name}")
        };
        let kind = entry.file_type().ok()?;
        if kind.is_dir() {
            read(&entry.path(), &path, into)?;
        } else if kind.is_file() {
            into.insert(path, std::fs::read(entry.path()).ok()?);
            if into.len() > LIMITS.files {
                return None;
            }
        }
    }
    Some(())
}

/// The files of the copy the installer carries of one of Tisty's own, read with no network.
pub fn copy_of(resources: &Path, id: &str) -> Option<BTreeMap<String, Vec<u8>>> {
    let id = OFFICIALS.into_iter().find(|one| *one == id)?;
    let mut contents = BTreeMap::new();
    read(&resources.join(CARRIED).join(id), "", &mut contents)?;
    Some(contents)
}

pub fn carried(resources: &Path, id: &str) -> Option<(Manifest, Locales)> {
    let package = Package::from_contents(copy_of(resources, id)?).ok()?;
    let manifest = tisty_plugin::manifest::read(package.manifest()).ok()?;
    let locales = locale::read(&manifest, &package).unwrap_or_default();
    Some((manifest, locales))
}

fn carried_name(resources: &Path, id: &str, tongue: &str) -> Option<String> {
    let (manifest, locales) = carried(resources, id)?;
    Some(locale::named(&locales, &manifest.name, tongue).to_owned())
}

/// What a plugin is called in the person's language, open or not: one of Tisty's own goes by what the installer's copy says.
pub fn named(resources: Option<&Path>, cache: &Path, record: &Installed, tongue: &str) -> String {
    resources
        .and_then(|resources| carried_name(resources, &record.id, tongue))
        .or_else(|| approved::called(cache, record, tongue))
        .unwrap_or_else(|| record.name.clone())
}

pub(crate) fn name_of(
    app: &tauri::AppHandle,
    session: &Mutex<Session>,
    record: &Installed,
) -> String {
    use tauri::Manager;
    let (cache, tongue) = {
        let now = held(session);
        (
            now.paths.plugins(),
            crate::native::lang(now.locale.as_deref()),
        )
    };
    let resources = app.path().resource_dir().ok();
    named(resources.as_deref(), &cache, record, tongue)
}
