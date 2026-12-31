use tisty_core::Config;
use tisty_plugin::approved::is_turned_off;

use super::record::installed;
use crate::Session;
use crate::platform::{Current, PluginFrames};

/// The person let them in, and nothing a frame of theirs asks for could reach the network.
pub(crate) fn community_on(session: &Session) -> bool {
    let_in(&session.config)
}

pub(crate) fn let_in(config: &Config) -> bool {
    config.community_plugins() && Current.frames_kept_off_the_network()
}

/// Whether this start opens a plugin Tisty did not make: only then can one be the reason it fails.
pub(crate) fn community_waits(session: &Session) -> bool {
    let home = session.paths.plugins();
    community_on(session)
        && installed(&home)
            .iter()
            .any(|record| !record.is_official() && !is_turned_off(&home, &record.id))
}
