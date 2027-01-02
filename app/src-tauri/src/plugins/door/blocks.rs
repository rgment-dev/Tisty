use tisty_core::State;
use tisty_core::api::syncing::agents;
use tisty_plugin::bridge::holds;
use tisty_plugin::record::Installed;

use crate::answers::papers::writable;
use crate::plugins::door::lending::{Drawn, opens_window};
use crate::{Answer, Refusal};

pub(crate) const WRITE: &str = "blocks.write";
const BLOCKS: &str = "ui.blocks";

/// Whether those permissions, as the window has them, let a plugin draw blocks.
pub(crate) fn draws_blocks(granted: &[String]) -> bool {
    granted.iter().any(|one| one == BLOCKS)
}

/// Whoever may write in a block: `alone`, with no yes of the person, only with a permission of its own.
pub(crate) fn may_write(record: Option<Installed>, alone: bool) -> Answer<Installed> {
    record
        .filter(|one| holds(one, BLOCKS) && (!alone || holds(one, WRITE)))
        .ok_or_else(|| Refusal::of("blockDenied"))
}

pub(crate) fn asks_first(
    root: &std::path::Path,
    state: &State,
    file: &str,
    plugin: &Installed,
    drawn: Drawn,
) -> Answer<bool> {
    writable(state, file)?;
    let kept = state
        .docs
        .values()
        .find(|one| one.file == file)
        .ok_or_else(|| Refusal::of("noSuchDoc"))?;
    if !opens_window(state, plugin, kept, drawn) {
        return Err(Refusal::of("blockKept"));
    }
    Ok(agents::owns(root, state, kept))
}

pub(crate) fn may_change(
    root: &std::path::Path,
    state: &State,
    file: &str,
    plugin: &Installed,
    drawn: Drawn,
    accepted: bool,
) -> Answer<()> {
    match asks_first(root, state, file, plugin, drawn)? && !accepted {
        true => Err(Refusal::of("blockKept")),
        false => Ok(()),
    }
}
