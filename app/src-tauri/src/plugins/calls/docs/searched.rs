#[cfg(tisty_flag = "plugin_api_next")]
use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use tisty_core::State;
use tisty_core::model::Kept;
use tisty_plugin::bridge::Method;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::calls::docs::DocAbove;
use tisty_plugin::calls::search::{DocsSearch, FOUND};
use tisty_plugin::calls::{Fault, read};

use super::cards::doc_card;
use crate::plugins::Pass;
use crate::plugins::kept::searching::{Asked, Cards};

pub fn asked(
    state: &State,
    pass: &Pass,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Asked, Fault> {
    let DocsSearch { query, limit, .. } = read(args)?;
    let readable = readable_docs(state, pass, stopped);
    let cards = carded(state, pass, &readable);
    Ok(Asked {
        plugin: pass.id().to_owned(),
        method: Method::DocsSearch,
        query: query.into_string(),
        most: limit.0.map_or(FOUND, |limit| limit.0),
        readable,
        cards,
        #[cfg(tisty_flag = "plugin_api_next")]
        above: BTreeMap::new(),
    })
}

/// A search of documents that looks only among those, or in every one the plugin reads.
#[cfg(tisty_flag = "plugin_api_next")]
pub fn asked_among(
    state: &State,
    pass: &Pass,
    (query, most): (String, usize),
    among: Option<&BTreeSet<tisty_core::model::DocId>>,
    above: &dyn Fn(&Kept) -> Option<DocAbove>,
    stopped: &dyn Fn() -> bool,
) -> Asked {
    let mut readable = readable_docs(state, pass, stopped);
    if let Some(among) = among {
        readable.docs.retain(|id, _| among.contains(id));
    }
    let cards = carded(state, pass, &readable);
    let of = |kept: &Kept| Some((kept.file.clone(), above(kept)?));
    let above = readable.docs.values().filter_map(of).collect();
    Asked {
        plugin: pass.id().to_owned(),
        method: Method::DocsSearch,
        query,
        most,
        readable,
        cards,
        above,
    }
}

fn carded(state: &State, pass: &Pass, readable: &State) -> Cards {
    let card = |kept: &Kept| (kept.file.clone(), doc_card(state, pass, kept));
    Cards::Docs(readable.docs.values().map(card).collect())
}

fn readable_docs(state: &State, pass: &Pass, stopped: &dyn Fn() -> bool) -> State {
    let mut readable = State::default();
    readable.docs = state
        .papers()
        .take_while(|_| !stopped())
        .filter(|kept| pass.reads(state, kept))
        .map(|kept| (kept.id, kept.clone()))
        .collect();
    readable
}
