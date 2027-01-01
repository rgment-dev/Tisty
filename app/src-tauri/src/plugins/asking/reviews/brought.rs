//! How what a plugin left waiting ended, and what came out of it.

use tisty_core::api::documents::awaiting::{Became, Name, Shelf};
use tisty_core::model::Kept as Paper;
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;

use crate::Session;
use crate::plugin_next::doc_reached;
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::synced::whose;
use crate::plugins::kept::why::failed;

/// How what it left waiting ended, even with Tisty closed in between. What cannot be read now is asked again later.
pub fn became(now: &Session, record: &Installed, name: &str) -> Result<Became, Fault> {
    match proposed_as(name) {
        Some(id) => Shelf::of(&now.paths)
            .became(id, &whose(record))
            .map_err(failed),
        None => Ok(Became::Gone),
    }
}

/// The document made from it, for who may read it: a new one takes the id of its proposal, and a call says which it made.
pub(crate) fn made(now: &Session, record: &Installed, name: &str) -> Result<Vec<Thing>, Fault> {
    let id = match name.parse() {
        Ok(Name::Called(id)) => Shelf::of(&now.paths)
            .made(id, &whose(record))
            .map_err(failed)?,
        _ => proposed_as(name),
    };
    told_if_read(now, record, id.and_then(|id| now.state.docs.get(&id)))
}

/// Nothing here keeps which document came out of the draft of an agent, so whoever settled it says which.
pub(crate) fn made_of_draft(
    now: &Session,
    record: &Installed,
    name: &str,
    file: &str,
) -> Result<Vec<Thing>, Fault> {
    match name.parse() {
        Ok(Name::AgentDraft(_)) => told_if_read(now, record, doc_named(&now.state, file)),
        _ => Err(Refused::Missing.into()),
    }
}

fn told_if_read(
    now: &Session,
    record: &Installed,
    kept: Option<&Paper>,
) -> Result<Vec<Thing>, Fault> {
    let kept = kept.filter(|kept| doc_reached(&now.state, record, kept));
    kept.map(|kept| {
        let said = serde_json::json!({ "doc": kept.file });
        serde_json::from_value(said).map_err(|_| Refused::Failed.into())
    })
    .into_iter()
    .collect()
}

pub(crate) fn proposed_as(name: &str) -> Option<ulid::Ulid> {
    match name.parse() {
        Ok(Name::Proposed(id) | Name::Called(id)) => Some(id),
        _ => None,
    }
}
