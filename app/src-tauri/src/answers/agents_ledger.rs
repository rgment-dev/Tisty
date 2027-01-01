//! Opens the book of what the person let Agents write on this computer: whatever reads it or keeps it comes this way.

use tisty_core::Paths;
use tisty_core::api::syncing::agents::Ledger;

/// Where Agents works with mirrors, one that cannot be read is theirs to put aside, and nothing is written over it.
pub(crate) fn open(paths: &Paths, here: &str) -> Ledger {
    Ledger::open_sparing(paths.data(), here, || mirrored(paths))
}

/// The same one, or none when it was written on another computer.
pub(crate) fn mine(paths: &Paths, here: &str) -> Option<Ledger> {
    Ledger::mine_sparing(paths.data(), here, || mirrored(paths))
}

// Turned off or not let write it may be let again, and by then what it goes by would be gone.
#[cfg(tisty_flag = "plugin_api_next")]
fn mirrored(paths: &Paths) -> bool {
    use crate::plugin_sheets::mirrors_agents;
    use crate::plugins::running::went::plugins_run_here;
    let all = tisty_plugin::approved::installed(&paths.plugins());
    plugins_run_here() && all.iter().any(mirrors_agents)
}

#[cfg(not(tisty_flag = "plugin_api_next"))]
fn mirrored(_: &Paths) -> bool {
    false
}
