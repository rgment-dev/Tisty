use tisty_core::api::documents::docs;
use tisty_core::{Op, Pen, State, Store};

use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::refused::Refused;

pub(in crate::mcp) fn wrote(store: &mut Store, id: tisty_core::model::DocId) -> bool {
    store.read_all().is_ok_and(|told| {
        told.iter()
            .any(|one| matches!(&one.op, Op::DocAdd { id: which, .. } if which == &id))
    })
}

pub(in crate::mcp) const UNSETTLED: &str = " Where its pages sit could not be settled just now — it settles by \
                         itself the next time the document is written or opened. Do not send \
                         this again.";

pub(in crate::mcp) fn retold(
    state: &State,
    store: &mut Store,
    doc: &str,
    body: &str,
) -> Result<(), Refused> {
    told_of(state, store, doc, body, false)
}

/// The same for a body read and not written: one another computer wrote over since is not told as the last.
pub(in crate::mcp) fn reread(
    state: &State,
    store: &mut Store,
    doc: &str,
    body: &str,
) -> Result<(), Refused> {
    told_of(state, store, doc, body, true)
}

fn told_of(
    state: &State,
    store: &mut Store,
    doc: &str,
    body: &str,
    read: bool,
) -> Result<(), Refused> {
    let mut told = state.settling(doc, body);
    if let Some(kept) = state.docs.values().find(|one| one.file == doc) {
        let said = tisty_core::event::Said::of(body).by(state.signed.alias.clone());
        let left =
            |data: &std::path::Path| docs::outwritten(data, state, store.device(), kept, &said);
        let behind = read && store.root().parent().is_some_and(left);
        if said.news_for(kept) && !behind {
            told.push(Op::DocSaid {
                id: kept.id,
                d: said,
            });
        }
    }
    if told.is_empty() {
        return Ok(());
    }
    store.write_batch(told).map(|_| ()).map_err(hitch)
}
