use std::collections::BTreeMap;
use std::sync::Mutex;

use serde_json::Value;
use tisty_core::api::documents::docs;
use tisty_core::api::syncing::agents;
use tisty_core::model::{DocId, FolderId, Kept};
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::docs::{DocsAppend, DocsCreate};
use tisty_plugin::calls::filing::{DocsMove, DocsSetFields, FieldsOf};
use tisty_plugin::calls::{Call, Change, Fault, Refused, read};

use super::worded::{self, Asked, Beyond, named};
use super::{Wish, waiting};
use crate::answers::agents_sync::bodies;
use crate::plugins::Pass;
use crate::plugins::asking::writing::body;
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::why::unread;
use crate::{Session, held};

/// What a call would touch, and nothing of how it would end: who makes one without the person learns no more than it knew.
pub struct Weighed {
    pub docs: BTreeMap<DocId, String>,
    pub folder: Option<FolderId>,
    pub title: String,
}

/// The calls that may wait for the person: those they are shown before they write.
pub fn waits(method: Method) -> bool {
    worded::answers(method)
}

/// What names it where it is kept.
pub fn named_as(method: Method) -> Option<&'static str> {
    match method {
        Method::DocsCreate => Some(DocsCreate::NAME),
        Method::DocsAppend => Some(DocsAppend::NAME),
        Method::Next(door) if waits(method) => Some(door.name),
        _ => None,
    }
}

/// The permission its documents are opened by.
pub const fn opens(method: Method) -> &'static str {
    Asked::opened_by(method)
}

/// What the yes to that ticket leaves in one document, when it shows that very call. A call whose end tells by itself
/// that it was done leaves nothing to name.
pub fn agreed_in(
    plugin: &str,
    ticket: &str,
    method: Method,
    args: &Value,
) -> Option<Option<String>> {
    let call = Wish::Words(Asked {
        method,
        args: args.clone(),
        tries: false,
    });
    let all = waiting();
    let (_, change) = all
        .get(plugin)
        .filter(|(one, change)| one == ticket && change.wish == call)?;
    let leaves = match (&change.beyond, change.docs.as_slice()) {
        (Some(Beyond::Founds(all)), _) => match all.as_slice() {
            [one] => Some(&one.text),
            _ => None,
        },
        (Some(Beyond::Adds), [one]) => Some(&one.whole),
        _ => None,
    };
    Some(leaves.map(|text| docs::print_of_text(text)))
}

/// Whether what a yes was about to leave is there, and the new document it made: it was written, though the call stayed.
pub fn landed(
    now: &Session,
    method: Method,
    over: &BTreeMap<DocId, String>,
    agreed: &str,
) -> Option<Option<DocId>> {
    let leaves = |body: &str| docs::print_of_text(body) == agreed;
    if method == Method::DocsCreate {
        let (file, _) = bodies(now).into_iter().find(|(_, body)| leaves(body))?;
        return doc_named(&now.state, &file).map(|kept| Some(kept.id));
    }
    let kept = now.state.docs.get(over.keys().next()?)?;
    let body = docs::read(&now.paths.docs(), &kept.file).ok()?;
    leaves(&body).then_some(None)
}

/// What waits is kept with one folder, which says who may be told of it, so it can name no other.
fn one_folder(items: &[FieldsOf]) -> Result<Option<FolderId>, Refused> {
    let mut named = items.iter().filter_map(|item| match &item.folder {
        Change::Set(at) => Some(at.0),
        Change::Keep | Change::Clear => None,
    });
    let first = named.next();
    match named.all(|at| Some(at) == first) {
        true => Ok(first),
        false => Err(Refused::Unfit),
    }
}

/// Only what it names has to be in reach. What else it would take along, or whether it can be done, is for the person.
pub fn weighed(
    session: &Mutex<Session>,
    pass: &Pass,
    method: Method,
    args: &Value,
) -> Result<Weighed, Fault> {
    if !waits(method) {
        return Err(Refused::Unknown.into());
    }
    let mut now = held(session);
    now.reload().map_err(|_| Refused::Failed)?;
    let state = &now.state;
    let one = |id: &str| {
        doc_named(state, id)
            .filter(|kept| pass.doc_within(state, kept, opens(method)))
            .ok_or(Refused::Missing)
    };
    let (all, folder): (Vec<&Kept>, Option<FolderId>) = match method {
        Method::DocsCreate => {
            let asked: DocsCreate = read(args)?;
            // What waits is kept with one title, and one print says that it was done.
            if asked.several() {
                return Err(Refused::Unfit.into());
            }
            let (said, folder) = asked.one()?;
            let text = body(said)?;
            if !agents::claimed(text) {
                return Err(Refused::Unfit.into());
            }
            return Ok(Weighed {
                docs: BTreeMap::new(),
                folder,
                title: docs::titled(text),
            });
        }
        Method::DocsAppend => {
            let asked: DocsAppend = read(args)?;
            body(&asked.text)?;
            (vec![one(asked.id.as_str())?], None)
        }
        method if named(method, DocsMove::NAME) => {
            let asked: DocsMove = read(args)?;
            if let Some(before) = &asked.before.0 {
                one(before.as_str())?;
            }
            let into = match asked.folder {
                Change::Set(at) => Some(at.0),
                Change::Keep | Change::Clear => None,
            };
            let all = asked.ids.into_iter().map(|id| one(id.as_str()));
            (all.collect::<Result<_, Refused>>()?, into)
        }
        _ => {
            let DocsSetFields { items, .. } = read(args)?;
            let items: Vec<FieldsOf> = items.into_iter().collect();
            let all = items.iter().map(|item| one(item.id.as_str()));
            (all.collect::<Result<_, Refused>>()?, one_folder(&items)?)
        }
    };
    let mut over = BTreeMap::new();
    let mut obeyed = false;
    for kept in &all {
        let says = docs::read(&now.paths.docs(), &kept.file).map_err(unread)?;
        obeyed |= agents::claimed(&says);
        over.insert(kept.id, docs::print_of_text(&says));
    }
    // The rest never ask the person anything, so there is nothing to wait for.
    if !obeyed {
        return Err(Refused::Unfit.into());
    }
    let title = all.first().and_then(|kept| kept.title.clone());
    Ok(Weighed {
        docs: over,
        folder,
        title: title.unwrap_or_default(),
    })
}
