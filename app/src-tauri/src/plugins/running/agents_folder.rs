//! Whether Tisty writes in the files of the agents: only while a plugin keeps their folder.

use std::sync::Mutex;

use tisty_core::Paths;
use tisty_core::api::syncing::agents::Ledger;
use tisty_plugin::keeping::{all_standing, folder_keeper};
use tisty_plugin::record::Installed;

use super::went::plugins_run_here;
use crate::plugins::door::mirrors::lets_mirrors_out;
use crate::plugins::kept::synced;
use crate::wiring::agents::whose;
use crate::{Refusal, Session, held};

/// Where no plugin runs none can be turned on, so nobody took the folder of the agents away.
pub fn folder_kept(paths: &Paths, community: bool) -> bool {
    !plugins_run_here() || folder_keeper(&paths.plugins(), &paths.private(), community).is_some()
}

/// Why Tisty writes nothing in the agents' files, when it does not.
pub fn agents_unwritten(paths: &Paths, community: bool) -> Option<Refusal> {
    if !plugins_run_here() {
        return None;
    }
    if folder_keeper(&paths.plugins(), &paths.private(), community).is_none() {
        return Some(Refusal::of("pluginWentAgents"));
    }
    // Its mirrors are what writes, or stopped, whoever shows the folder.
    let all = all_standing(&paths.plugins(), community);
    let agents = all.iter().find(|one| mirrors_agents(one));
    agents.and_then(|agents| mirrors_held(paths, agents))
}

// One of 1.0 has no such permission, and Tisty writes for it as it always did.
fn mirrors_held(paths: &Paths, agents: &Installed) -> Option<Refusal> {
    if !lets_mirrors_out(agents) {
        return Some(Refusal::of("agentsDenied"));
    }
    // The old round would begin it again over the one nobody can read, before it is put aside.
    Ledger::is_damaged(paths.data()).then(|| Refusal::of("agentsBookDamaged"))
}

/// Whether that is the Agents that works with mirrors.
pub fn mirrors_agents(record: &Installed) -> bool {
    record.speaks_next() && synced::whose(record) == whose()
}

/// Asked by the window, which offers and runs what writes in the agents' files only while somebody keeps their folder.
#[tauri::command(async)]
pub fn agents_kept(session: tauri::State<'_, Mutex<Session>>) -> bool {
    let (paths, community) = {
        let now = held(&session);
        (now.paths.clone(), now.config.community_plugins())
    };
    folder_kept(&paths, community)
}
