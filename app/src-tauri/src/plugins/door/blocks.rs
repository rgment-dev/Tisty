use tisty_core::State;
use tisty_core::api::syncing::agents;
use tisty_plugin::record::Installed;

use crate::answers::papers::writable;
use crate::plugins::door::lending::{Drawn, opens_window};
use crate::{Answer, Refusal};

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
