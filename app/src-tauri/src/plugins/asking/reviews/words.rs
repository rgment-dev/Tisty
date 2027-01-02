//! What something that waits says, for who may be shown it.

use std::borrow::Cow;
use std::sync::Mutex;

use crate::plugins::Pass;
use tisty_core::api::documents::awaiting::{Name, Shelf, Waits};
use tisty_core::api::syncing::agents;
use tisty_core::model::Kept as Paper;
use tisty_plugin::calls::things::FieldsRead;
use tisty_plugin::calls::{Fault, Refused};

use super::called;
use super::told::{Place, follows, may_read, place_of, shown, with_agents, would_be};
use crate::plugins::kept::fields;
use crate::plugins::kept::why::failed;
use crate::{Session, held};

/// What something that waits says, for who may be shown it. To be covered by whoever hands it on.
pub(crate) fn words(now: &Session, pass: &Pass, name: &str) -> Result<String, Fault> {
    let name: Name = name.parse().map_err(|()| Refused::Missing)?;
    let shelf = Shelf::of(&now.paths);
    let all = with_agents(now, shelf.cards().map_err(failed)?);
    let mut all = all.iter().filter(|one| one.name == name);
    if !all.any(|one| shown(now, pass, one)) {
        return Err(Refused::Missing.into());
    }
    // It may be several files, and none of them is what waits by itself.
    if let Name::AgentDraft(_) = name {
        return Err(Refused::Unfit.into());
    }
    words_of(now, &name).ok_or_else(|| Refused::Missing.into())
}

/// Of a proposal alone: a draft may be several files, and a call is no words.
fn words_of(now: &Session, name: &Name) -> Option<String> {
    match name {
        Name::Proposed(id) => Shelf::of(&now.paths).read(*id).map(|one| one.text),
        Name::AgentChange(id) => now.state.proposals.get(id).map(|one| one.body.clone()),
        Name::AgentDraft(_) | Name::Called(_) | Name::Other(_) => None,
    }
}

/// What the headers of the words that wait say: those of the document, and those its words begin with.
pub(crate) fn headers_told(
    session: &Mutex<Session>,
    pass: &Pass,
    one: &Waits,
) -> (Option<FieldsRead>, Option<FieldsRead>) {
    let text = readable(&held(session), pass, one);
    let Some(text) = text.as_deref().map(fields::covered) else {
        return (None, None);
    };
    let said = |all: Option<FieldsRead>| all.filter(|all| !all.0.is_empty());
    (said(fields::of(&text)), said(fields::in_the_words(&text)))
}

/// Whoever may be shown those words may be told their headers, unless a yes would leave a type kept from the plugin.
pub(crate) fn readable(now: &Session, pass: &Pass, one: &Waits) -> Option<String> {
    if !shown(now, pass, one) {
        return None;
    }
    let here = Cow::Borrowed(&*now.state);
    let new = ulid::Ulid::generate();
    let (state, id, folder, page_of) = match (place_of(now, one)?, &one.name) {
        (Place::In(kept), _) => (here, kept.id, kept.folder, kept.page_of),
        (Place::Into(folder), Name::Called(_)) => {
            let (state, at) = called::ground(now, true, folder)?;
            (state, new, Some(at), None)
        }
        (Place::Into(folder), _) => (here, new, folder, None),
    };
    let text = whole(now, one)?;
    let made = Paper {
        page_of,
        ..would_be(now, id, folder, &text)?
    };
    let told = match one.name {
        // No call shows a plugin the words of one that waits, so they are told as those of a document are.
        Name::Called(_) => may_read(&state, pass, &made),
        _ => follows(now, pass, Place::In(&made)),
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
            called::sent(&shelf, &call)
        }
        Name::AgentChange(id) => {
            let change = now.state.proposals.get(&id);
            change.filter(|change| change.print == one.print)?;
            words_of(now, &one.name)
        }
        Name::Proposed(_) | Name::Other(_) => words_of(now, &one.name),
    }
}
