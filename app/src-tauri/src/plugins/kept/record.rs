use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use tisty_plugin::given;
use tisty_plugin::record::{Installed, RECORDS};

use crate::{Answer, Refusal};

pub(crate) fn records_at(cache: &Path) -> PathBuf {
    cache.join(RECORDS)
}

pub(crate) use tisty_plugin::approved::installed;

pub fn installed_versions(cache: &Path) -> BTreeMap<String, String> {
    installed(cache)
        .into_iter()
        .map(|one| (one.id, one.version))
        .collect()
}

// A script that runs reads it meanwhile, and half of it would say that the plugin is gone.
pub(crate) fn in_one(at: &Path, said: &[u8]) -> std::io::Result<()> {
    tisty_core::store::write_atomic(at, said).map_err(std::io::Error::other)
}

pub(crate) fn record_of(cache: &Path, id: &str) -> Answer<Installed> {
    if !tisty_plugin::manifest::id_well_formed(id) {
        return Err(Refusal::of("invalid"));
    }
    tisty_plugin::approved::record(cache, id).ok_or_else(|| Refusal::of("gone"))
}

pub fn let_go_unserved(cache: &Path) {
    for mut record in installed(cache) {
        if record.let_go_unserved() {
            let _ = recorded(cache, record);
        }
    }
}

/// Before anything weighs or opens a plugin: what a Tisty without the next minor took out of its record.
#[cfg(tisty_flag = "plugin_api_next")]
pub fn given_again(cache: &Path, hold: given::Hold<'_>) {
    for mut record in installed(cache) {
        if given::put_back(cache, &mut record, hold) {
            let _ = recorded(cache, record);
        }
    }
}

pub(crate) fn recorded(cache: &Path, record: Installed) -> Answer<Installed> {
    let unwritable = || Refusal::of("unwritable");
    let said = serde_json::to_vec_pretty(&record).map_err(|_| unwritable())?;
    let at = records_at(cache).join(format!("{}.json", record.id));
    given::beside(cache, &record, || in_one(&at, &said)).map_err(|_| unwritable())?;
    Ok(record)
}
