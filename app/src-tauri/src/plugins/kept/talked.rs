use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use tisty_plugin::bridge::may_talk;
use tisty_plugin::record::Installed;

const TALKED: &str = "addon-talked";

/// Apart from the record of the plugin, which an older Tisty writes anew without what it does not know.
fn mark(private: &Path, id: &str) -> PathBuf {
    private.join(TALKED).join(id)
}

/// Kept before the plugin reads the first word of an agent: whoever cannot keep it hands over nothing.
#[cfg(any(test, tisty_flag = "plugin_api_next"))]
pub fn keep(private: &Path, id: &str) -> tisty_core::Result<()> {
    known().these.insert(id.to_owned());
    let at = mark(private, id);
    std::fs::create_dir_all(private.join(TALKED))?;
    tisty_core::store::write_atomic(&at, b"")
}

/// Whether the plugin ever talked with an agent on this computer, whatever it is allowed now. When nobody can tell, it did.
pub fn ever(private: &Path, id: &str) -> bool {
    mark(private, id).try_exists().unwrap_or(true)
}

/// Whether what this plugin writes may be what an agent told it, now or before the person took that back.
pub fn converses(record: &Installed) -> bool {
    talked(&record.id) || may_talk(record)
}

/// Whether what it sends may be what an agent told it: it may talk with one now, or it did once.
pub fn talks(private: &Path, record: &Installed) -> bool {
    converses(record) || ever(private, &record.id)
}

/// Goes only after the data of the plugin, which may hold what the agent said.
pub fn forget(private: &Path, id: &str) -> std::io::Result<()> {
    match std::fs::remove_file(mark(private, id)) {
        Err(why) if why.kind() != ErrorKind::NotFound => Err(why),
        _ => {
            known().these.remove(id);
            Ok(())
        }
    }
}

/// Those that talked, held at hand because every write of a plugin asks.
#[derive(Default)]
struct Known {
    these: BTreeSet<String>,
    /// Nobody could tell which, so any of them may have.
    any: bool,
}

static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);

fn known() -> MutexGuard<'static, Known> {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Read once, as Tisty starts.
pub fn remembered(private: &Path) {
    let all =
        std::fs::read_dir(private.join(TALKED)).and_then(Iterator::collect::<Result<Vec<_>, _>>);
    let mut known = known();
    match all {
        Ok(all) => {
            let names = all
                .into_iter()
                .filter_map(|one| one.file_name().into_string().ok());
            known.these.extend(names);
        }
        Err(why) => known.any |= why.kind() != ErrorKind::NotFound,
    }
}

/// As `ever`, by what was read as Tisty started and what talked since.
pub fn talked(id: &str) -> bool {
    let known = known();
    known.any || known.these.contains(id)
}

#[cfg(test)]
#[path = "talked_test.rs"]
mod tests;
