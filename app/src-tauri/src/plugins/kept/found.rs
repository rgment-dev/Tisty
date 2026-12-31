use std::sync::Mutex;

use tisty_core::model::{FolderId, Kept};
use tisty_core::{State, Task};
use tisty_plugin::calls::{Fault, Listed};

use super::why;
use crate::Session;

// In one answer; what is left out is said with `next`, never dropped in silence.
pub(crate) const MOST_ITEMS: usize = 500;

/// The state brought up to what others wrote, before anything is looked for in it.
pub(crate) fn caught_up(session: &Mutex<Session>) -> Result<(), Fault> {
    crate::session::caught_up(session).map_err(why::unread)
}

pub(crate) fn listed<T, C>(
    mut found: impl Iterator<Item = T>,
    id: impl Fn(&T) -> String,
    card: impl Fn(T) -> C,
) -> Listed<C> {
    let mut last = None;
    let items: Vec<C> = found
        .by_ref()
        .take(MOST_ITEMS)
        .map(|one| {
            last = Some(id(&one));
            card(one)
        })
        .collect();
    let next = last.filter(|_| found.next().is_some());
    Listed { items, next }
}

pub(crate) fn list_of(task: &Task) -> Option<String> {
    task.list.map(|list| list.to_string())
}

pub(crate) fn doc_named<'a>(state: &'a State, id: &str) -> Option<&'a Kept> {
    state.papers().find(|kept| kept.file == id)
}

pub(crate) fn folders_up(state: &State, from: Option<FolderId>) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = from;
    while let Some(id) = at {
        if out.len() > state.folders.len() {
            break;
        }
        out.push(id.to_string());
        at = state.folders.get(&id).and_then(|folder| folder.parent);
    }
    out
}
