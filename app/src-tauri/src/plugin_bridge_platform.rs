use tisty_plugin::calls::Listed;
use tisty_plugin::calls::computer::{SyncMode, SyncState, WslDistro};

use crate::Session;
use crate::platform::{Current, Distros};
use crate::wiring::places::Registered;

// Read from what is registered and what runs: a distro's own files are never opened, since that would start it.
pub fn distros() -> Listed<WslDistro> {
    Listed::whole(listed(Current.registered(), &Current.running()))
}

// How this computer syncs and when it last did: never where, with whom or under which account.
pub fn sync_state(session: &Session) -> SyncState {
    // Asked without a way to reach the cloud, so no carrier is built and no key is read with the session held.
    let chosen = tisty_carrier::chosen_with(session.config.sync.as_ref(), None).chosen;
    let mode = match chosen {
        tisty_carrier::Chosen::Folder => SyncMode::Folder,
        tisty_carrier::Chosen::Cloud => SyncMode::Cloud,
        tisty_carrier::Chosen::Alone | tisty_carrier::Chosen::Later => SyncMode::Off,
    };
    let last = session.config.synced_at.filter(|_| mode != SyncMode::Off);
    SyncState {
        mode,
        last_at: last.map(|at| at.to_string()),
    }
}

pub fn listed(registered: Vec<Registered>, running: &[String]) -> Vec<WslDistro> {
    registered
        .into_iter()
        .map(|one| WslDistro {
            running: running.contains(&one.name),
            id: one.id,
            name: one.name,
        })
        .collect()
}

#[cfg(test)]
#[path = "plugin_bridge_platform_test.rs"]
mod tests;
