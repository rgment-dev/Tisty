use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const TALKED: &str = "addon-talked";

/// Apart from the record of the plugin, which an older Tisty writes anew without what it does not know.
fn mark(private: &Path, id: &str) -> PathBuf {
    private.join(TALKED).join(id)
}

/// Kept before the plugin reads the first word of an agent: whoever cannot keep it hands over nothing.
// Until the piece that talks is in, nobody writes it.
#[allow(dead_code)]
pub fn keep(private: &Path, id: &str) -> tisty_core::Result<()> {
    let at = mark(private, id);
    std::fs::create_dir_all(private.join(TALKED))?;
    tisty_core::store::write_atomic(&at, b"")
}

/// Whether the plugin ever talked with an agent on this computer, whatever it is allowed now. When nobody can tell, it did.
pub fn ever(private: &Path, id: &str) -> bool {
    mark(private, id).try_exists().unwrap_or(true)
}

/// Whether what it sends may be what an agent told it: it may talk with one now, or it did once.
pub fn talks(private: &Path, record: &tisty_plugin::record::Installed) -> bool {
    crate::plugin_docs::converses(record) || ever(private, &record.id)
}

/// Goes only after the data of the plugin, which may hold what the agent said.
pub fn forget(private: &Path, id: &str) -> std::io::Result<()> {
    match std::fs::remove_file(mark(private, id)) {
        Err(why) if why.kind() != ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

#[cfg(test)]
#[path = "plugin_talked_test.rs"]
mod tests;
