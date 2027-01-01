//! What a proposal has to be.

use crate::plugins::Pass;
use tisty_core::api::documents::places::Making;
use tisty_core::api::documents::policy;
use tisty_core::api::syncing::agents::{self, Card, Kind as Written};
use tisty_core::model::{FolderId, Kept as Paper};
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::manifest::Root;

use super::PROPOSE;
use crate::Session;
use crate::plugins::asking::writing::{Ideas, opens_to_change, refused, stays_as_it_is};
use crate::plugins::kept::kinds::own_kinds;

/// What a proposal has to be when it is made, and still be when the person says yes to it.
pub(crate) fn fits_a_change(
    now: &Session,
    pass: &Pass,
    kept: &Paper,
    (was, will): (&str, &str),
) -> Result<(), Fault> {
    opens_to_change(now, &|| pass.holds_root(PROPOSE, Root::Agents), kept).and_then(|opened| {
        let class = policy::class_held(&now.paths.docs(), &now.state, kept);
        stays_as_it_is(opened, class, (was, will), Ideas::AsTheyAre)
    })?;
    match Card::of(was).is_some() && agents::proposable(was, will).is_err() {
        true => Err(Refused::Unfit.into()),
        false => Ok(()),
    }
}

pub(crate) fn fits_something_new(
    now: &Session,
    plugin: &str,
    folder: Option<FolderId>,
    text: &str,
) -> Result<(), Fault> {
    if agents::claimed(text) || !own_kinds(text, plugin) {
        return Err(Refused::Unfit.into());
    }
    if let Some(at) = folder {
        crate::folder_open(&now.state, at, true).map_err(refused)?;
    }
    crate::answers::placing::may_make(now, folder, None, Making::Doc)
        .map_err(|_| Refused::Unfit.into())
}

// The folder of assistants has its own round, which writes these in a file that an assistant runs.
pub(crate) fn assistants_run(text: &str) -> bool {
    Card::of(text).is_some_and(|card| card.kind == Written::Hook)
}
