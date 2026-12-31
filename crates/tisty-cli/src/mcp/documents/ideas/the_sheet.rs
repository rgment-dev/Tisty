use tisty_core::api::links::brainstorm;
use tisty_core::model::Kept;
use tisty_core::{Paths, State};

use crate::mcp::kept::doc_names::doc_named;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::sights::{KEPT_FROM_AGENTS, kept_from_agents};

pub(in crate::mcp) fn sheet<'a>(paths: &Paths, state: &'a State) -> Option<(&'a Kept, String)> {
    brainstorm::said_sheet(&paths.docs(), state)
}

pub(in crate::mcp) fn sheet_named<'a>(
    paths: &Paths,
    state: &'a State,
    file: &str,
) -> Option<(&'a Kept, String)> {
    let kept = state.docs.values().find(|one| one.file == file)?;
    brainstorm::sheet_of(&paths.docs(), kept)
}

pub(super) fn may_be_made(state: &State) -> Result<(), Refused> {
    match kept_from_agents(state) {
        true => Err(Refused::Tool(format!(
            "{KEPT_FROM_AGENTS} Nothing was written."
        ))),
        false => Ok(()),
    }
}

pub(in crate::mcp) fn sheet_may_start(
    paths: &Paths,
    state: &State,
    placed: bool,
) -> Result<(), Refused> {
    if let Some((kept, _)) = sheet(paths, state) {
        return Err(Refused::Tool(format!(
            "the person's Ideas sheet is already {}, and there is only ever one: add these ideas \
             to it with `doc_edit` (`mode: \"append\"`). Nothing was written.",
            doc_named(state, &kept.file)
        )));
    }
    may_be_made(state)?;
    if placed {
        return Err(Refused::Tool(
            "Ideas is pinned at the top of the Library on its own: send it without `folder` \
             or `page_of`. Nothing was written."
                .into(),
        ));
    }
    Ok(())
}

pub(in crate::mcp) fn no_pages_on_a_sheet(state: &State, file: &str) -> Refused {
    Refused::Tool(format!(
        "{} is Ideas, a sheet of ideas the window keeps pinned on its own: it holds no pages \
         and is no page. Hang the page under the document of its subject.",
        doc_named(state, file)
    ))
}

pub(in crate::mcp) fn sheet_stays_put(state: &State, file: &str) -> Refused {
    Refused::Tool(format!(
        "{} is Ideas, pinned at the top of the Library on its own: it goes in no folder and \
         joins no other document's languages, and it is never archived or deleted, since every \
         idea on it would go with it and Tisty would start an empty sheet in its place. Nothing \
         was changed.",
        doc_named(state, file)
    ))
}

pub(in crate::mcp) fn nothing_but_ideas(state: &State, file: &str) -> Refused {
    Refused::Tool(format!(
        "{} is Ideas, and everything on it is an idea of a few words: a file added at its \
         end would be glued onto the last idea. Attach it to the document or the task its \
         subject belongs to. Nothing was copied.",
        doc_named(state, file)
    ))
}

pub(in crate::mcp) fn whole_sheet_refused(state: &State, which: &str) -> Refused {
    Refused::Tool(format!(
        "{} is Ideas, where the person's ideas wait: marking it would let one click delete \
         them all. Mark the ideas that had their day instead, each as `{which}#` and its \
         heading. The whole sheet is never archived or deleted.",
        doc_named(state, which)
    ))
}
