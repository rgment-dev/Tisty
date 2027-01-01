use tisty_core::model::Kept;
use tisty_core::state::State;
use tisty_plugin::bridge::{Seen, Target, reaches};
use tisty_plugin::record::Installed;

use crate::plugins::door::reach::{held_back, ruled_for};

/// Whether the person keeps it from plugins and gave this one no permission for it. One in a folder this one was not
/// given is not hidden, only out of its reach.
pub fn hidden(state: &State, record: &Installed, kept: &Kept) -> bool {
    let ruled = ruled_for(state, &record.id, kept);
    let of_its_type = Target::Doc {
        folders: &[],
        root: None,
        held_back: false,
        kind: ruled.kind(),
    };
    let private = match ruled.seen {
        Seen::Visible => false,
        Seen::Own | Seen::Hidden => !reaches(record, "docs.read", of_its_type),
    };
    private || held_back(record, || state.shut(kept.id))
}
