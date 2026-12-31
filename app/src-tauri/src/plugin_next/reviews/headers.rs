//! What the headers of the words that wait say, for who may be shown those words.
use std::sync::Mutex;

use tisty_core::api::documents::awaiting::{Name, Shelf, Waits};
use tisty_core::api::syncing::agents;
use tisty_plugin::calls::things::FieldsRead;
use tisty_plugin::record::Installed;
use ulid::Ulid;

use super::{Place, calls, follows, may_read, place_of, shown, words_of, would_be};
use crate::answers::agent_changes::veiled_text;
use crate::plugin_bridge::fields;
use crate::{Session, held};

/// Those of the document, and those its words begin with.
pub(super) fn told(
    session: &Mutex<Session>,
    record: &Installed,
    one: &Waits,
) -> (Option<FieldsRead>, Option<FieldsRead>) {
    let text = readable(&held(session), record, one);
    let Some(text) = text.as_deref().map(veiled_text) else {
        return (None, None);
    };
    let said = |all: Option<FieldsRead>| all.filter(|all| !all.0.is_empty());
    (said(fields::of(&text)), said(fields::in_the_words(&text)))
}

/// Whoever may be shown those words may be told their headers, unless a yes would leave a type kept from the plugin.
fn readable(now: &Session, record: &Installed, one: &Waits) -> Option<String> {
    if !shown(now, record, one) {
        return None;
    }
    let (id, folder) = match place_of(now, one)? {
        Place::In(kept) => (kept.id, kept.folder),
        Place::Into(folder) => (Ulid::generate(), folder),
    };
    let text = whole(now, one)?;
    let made = would_be(now, id, folder, &text)?;
    let told = match one.name {
        // No call shows a plugin the words of one that waits, so they are told as those of a document are.
        Name::Called(_) => may_read(now, record, &made),
        _ => follows(now, record, Place::In(&made)),
    };
    told.then_some(text)
}

/// None when what waits is no whole document, or is no longer what was listed.
fn whole(now: &Session, one: &Waits) -> Option<String> {
    match one.name {
        Name::AgentDraft(id) => {
            let draft = now.state.drafts.get(&id);
            let made = &draft.filter(|draft| draft.print == one.print)?.made;
            let whom = agents::suggested(made)?;
            let docs = agents::documents(made, &whom, &now.config.device_id).ok()?;
            docs.into_iter().next().map(|(_, body)| body)
        }
        Name::Called(id) => {
            let shelf = Shelf::of(&now.paths);
            let call = shelf.call(id).filter(|call| call.docs.is_empty())?;
            calls::sent(&shelf, &call)
        }
        Name::AgentChange(id) => {
            let change = now.state.proposals.get(&id);
            change.filter(|change| change.print == one.print)?;
            words_of(now, &one.name)
        }
        Name::Proposed(_) | Name::Other(_) => words_of(now, &one.name),
    }
}
