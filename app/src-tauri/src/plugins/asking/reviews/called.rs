//! A call over documents of assistants while it waits: what it is of, and who is told of it.
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::Value;
use tisty_core::api::documents::awaiting::{
    By, Called, Calling, Kind, Name, Proposed, Shelf, Waits,
};
use tisty_core::event::Thing as Kept;
use tisty_plugin::bridge::{Method, holds};
use tisty_plugin::calls::things::{Outcome, Settled};
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;
use ulid::Ulid;

use super::told::{folder_reached, reads_once_made};
use super::{DOCS, PROPOSE, READ, may_read, settled};
use crate::answers::agent_changes::veiled_text;
use crate::plugin_next::{doc_within, read_through};
use crate::plugins::Pass;
use crate::plugins::asking::agents::write::{self, Weighed};
use crate::plugins::kept::synced::whose;
use crate::plugins::kept::why::failed;
use crate::{Session, held};

/// Leaves it waiting. Whether it can be done is judged when the person opens it, and never told to who only tries.
pub(crate) fn leave(
    session: &Mutex<Session>,
    pass: &Pass,
    method: Method,
    args: &Value,
) -> Result<Settled, Fault> {
    let record = pass.whole();
    pass.needs(PROPOSE)?;
    let Weighed {
        docs,
        folder,
        title,
    } = write::weighed(session, pass, method, args)?;
    let reached = |at| folder_reached(&held(session), record, write::opens(method), Some(at));
    if folder.is_some_and(|at| !reached(at)) {
        return Err(Refused::Missing.into());
    }
    let args = serde_json::to_string(args).map_err(|_| Refused::Failed)?;
    let calling = Calling {
        by: &whose(record),
        method: write::named_as(method).ok_or(Refused::Unknown)?,
        args: &args,
        docs: &docs,
        folder,
        title: &veiled_text(&title),
        at: jiff::Timestamp::now(),
    };
    let shelf = Shelf::of(&held(session).paths);
    match shelf.leave(&calling).map_err(failed)? {
        Proposed::As(id) => Ok(settled(
            Outcome::Waiting,
            Some(Name::Called(id).to_string()),
        )),
        Proposed::Same => Ok(settled(Outcome::Done, None)),
        Proposed::TooLong => Err(Refused::TooBig.into()),
        Proposed::Full => Err(Refused::Full.into()),
        Proposed::Changed | Proposed::Unfit => Err(Refused::Unfit.into()),
    }
}

/// The four that may wait, whatever a card on the disk names.
pub(crate) fn method_of(call: &Called) -> Option<Method> {
    Method::named(&call.method).filter(|one| write::waits(*one))
}

/// Those a plugin may be told of, and every document of them is still there.
pub(crate) fn shown_to(now: &Session, record: &Installed) -> tisty_core::Result<Vec<Called>> {
    let mut all = Shelf::of(&now.paths).calls()?;
    all.retain(|call| stands(now, call) && shown(now, record, call));
    Ok(all)
}

/// It is all or nothing, so with one of its documents gone it is of nothing.
pub(super) fn stands(now: &Session, call: &Called) -> bool {
    let docs = call.docs.keys().map(|id| Kept::Doc(*id));
    let mut all = docs.chain(call.folder.map(Kept::Folder));
    all.all(|one| now.state.thing_stands(&one))
}

/// Those told in that document, or in that folder when they put something new there. Where something goes that is a
/// document already is told in the document alone.
pub(crate) fn waiting_at(now: &Session, of: Option<&Kept>) -> tisty_core::Result<Vec<Called>> {
    let mut all = Shelf::of(&now.paths).calls()?;
    all.retain(|call| {
        stands(now, call)
            && match of {
                Some(Kept::Doc(id)) => call.docs.contains_key(id),
                Some(Kept::Folder(at)) => call.docs.is_empty() && call.folder == Some(*at),
                _ => false,
            }
    });
    Ok(all)
}

/// Whether a plugin is told of it: only while it reaches every document of it, so none is given away by the others.
pub(crate) fn shown(now: &Session, record: &Installed, call: &Called) -> bool {
    let Some(method) = method_of(call) else {
        return false;
    };
    let all = |reached: &dyn Fn(&tisty_core::model::Kept) -> bool| {
        let mut docs = call.docs.keys();
        docs.all(|id| now.state.docs.get(id).is_some_and(reached))
    };
    let into = |permission: &str| {
        call.folder
            .is_none_or(|at| folder_reached(now, record, permission, Some(at)))
    };
    let through = write::opens(method);
    let own = call.by == whose(record)
        && holds(record, PROPOSE)
        && into(through)
        && all(&|kept| doc_within(&now.state, record, kept, through));
    let once_made = || {
        let text = || sent(&Shelf::of(&now.paths), call);
        !call.docs.is_empty()
            || text()
                .is_some_and(|text| reads_once_made(now, record, (call.id, call.folder), &text))
    };
    own || into(READ)
        && into(DOCS)
        && all(&|kept| read_through(now, record, kept, READ))
        && once_made()
}

pub(crate) fn reads(now: &Session, record: &Installed, call: &Called) -> bool {
    let mut docs = call.docs.keys().map(|id| now.state.docs.get(id));
    docs.all(|kept| kept.is_some_and(|kept| may_read(now, record, kept)))
}

/// Where each of its documents is, and the print of what it said when the call was left.
pub(crate) fn files(now: &Session, call: &Called) -> Vec<(PathBuf, String, String)> {
    let docs = call.docs.iter().filter_map(|(id, said)| {
        let kept = now.state.docs.get(id)?;
        Some((now.paths.docs(), kept.file.clone(), said.clone()))
    });
    docs.collect()
}

/// The text it would make or add, as the plugin sent it.
pub(crate) fn sent(shelf: &Shelf, call: &Called) -> Option<String> {
    let args: Value = serde_json::from_str(&shelf.args(call)?).ok()?;
    args["text"].as_str().map(str::to_owned)
}

/// Whoever left it takes it back, unless the person's yes is writing it by now.
pub(crate) fn take_back(shelf: &Shelf, id: Ulid, record: &Installed) -> tisty_core::Result<bool> {
    let taking = taking();
    match taking.contains(&id) {
        true => Ok(false),
        false => shelf.take_back(id, &whose(record)),
    }
}

/// As one more thing that waits. Its title is told only to who may read them all.
pub(crate) fn waits(now: &Session, record: &Installed, call: Called) -> Waits {
    let reads = reads(now, record, &call);
    Waits {
        name: Name::Called(call.id),
        kind: match call.docs.is_empty() {
            true => Kind::New,
            false => Kind::Change,
        },
        of: match call.docs.keys().next() {
            Some(first) => Some(Kept::Doc(*first)),
            None => call.folder.map(Kept::Folder),
        },
        by: By::Plugin(call.by),
        at: call.at,
        print: call.print,
        title: if reads { call.title } else { String::new() },
        why: None,
    }
}

static TAKING: Mutex<BTreeSet<Ulid>> = Mutex::new(BTreeSet::new());

pub(crate) fn taking() -> MutexGuard<'static, BTreeSet<Ulid>> {
    TAKING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// While a yes writes, there is no no to it.
pub(crate) struct Taking(Ulid);

impl Taking {
    pub(super) fn begins(id: Ulid) -> Option<Self> {
        taking().insert(id).then_some(Self(id))
    }
}

impl Drop for Taking {
    fn drop(&mut self) {
        taking().remove(&self.0);
    }
}
