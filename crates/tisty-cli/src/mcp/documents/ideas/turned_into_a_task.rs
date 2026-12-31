use tisty_core::api::links::brainstorm;
use tisty_core::event::Idea;
use tisty_core::{Paths, State, Store};

use super::filing::{still_waits, taken_off};
use super::idea_names::named_idea;
use super::sheet_named;
use crate::mcp::kept::doc_names::doc_named;
use crate::mcp::kept::filed_ideas::Filed;

// The idea becomes the task, as the window's «Turn into a task» makes it, so it waits nowhere twice.
pub(in crate::mcp) fn made_a_task(
    paths: &Paths,
    state: &State,
    store: &mut Store,
    source: &str,
) -> Option<Filed> {
    let (doc, heading) = named_idea(source)?;
    let (kept, body) = sheet_named(paths, state, doc)?;
    let named = doc_named(state, &kept.file);
    let found: Vec<Idea> = brainstorm::ideas_on(&body)
        .into_iter()
        .filter(|one| one.heading == heading)
        .collect();
    Some(match found.as_slice() {
        [idea] => match taken_off(paths, state, store, kept, idea) {
            Some(()) => Filed {
                said: format!(
                    " The idea it came from left {named}, as turning it into a task from the \
                     window does."
                ),
                off: true,
            },
            None => still_waits(&named, idea, "this task"),
        },
        [] => Filed {
            said: format!(
                " No idea on {named} is headed {heading:?}, so the one this task came from still \
                 waits there: mark it `moved` with `doc_annotate` (`action: \"flag\"`), `instead` \
                 this task."
            ),
            off: false,
        },
        _ => Filed {
            said: format!(
                " {} ideas on {named} carry that heading, so none was taken off: mark the one \
                 this task came from with `doc_annotate` (`action: \"flag\"`), `moved` to it.",
                found.len()
            ),
            off: false,
        },
    })
}
