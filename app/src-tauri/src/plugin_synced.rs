use std::path::Path;

use tisty_core::event::Whose;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::store::SYNCED;
use tisty_plugin::record::Installed;
use tisty_plugin::trust::Provenance;

use crate::session::Session;

/// How the log names a plugin: one the person installed by hand can take any id, so it is never the one published.
pub fn whose(record: &Installed) -> Whose {
    Whose {
        plugin: record.id.clone(),
        loose: record.provenance == Provenance::Loose,
    }
}

/// Taken back, what the plugin sent to the other computers stays whole on this one, and there as it was. Given again, the
/// copy goes, or it would come back once it is deleted there.
pub fn turned(session: &Session, was: &Installed, now: &Installed) -> Result<(), Refused> {
    let private = session.paths.private();
    // Published where it was by hand, the log knows it as another, and what was sent as the first would be out of its sight.
    let same = whose(was) == whose(now);
    match (holds(was, SYNCED), holds(now, SYNCED) && same) {
        (true, false) => crate::plugin_aside::copied(&private, was, &session.state),
        (false, true) => crate::plugin_aside::joined(&private, now, &session.state),
        _ => Ok(()),
    }
}

/// The same for what changed with no person asking, as a version Tisty brings.
pub fn settled(session: &Session, before: &[Installed], cache: &Path) {
    for now in tisty_plugin::approved::installed(cache) {
        if let Some(was) = before.iter().find(|was| was.id == now.id) {
            let _ = turned(session, was, &now);
        }
    }
}
