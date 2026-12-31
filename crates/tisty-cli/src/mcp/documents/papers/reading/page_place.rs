use tisty_core::api::documents::{attach, docs};
use tisty_core::api::links::refs;
use tisty_core::{Paths, State, Store};

use crate::mcp::documents::cards::{Spot, card_alone, card_moved, carried_off, line_of};
use crate::mcp::documents::told::{reread, retold};
use crate::mcp::kept::doc_names::doc_named;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::mistaken::{named_document, no_document_by_that_id};
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::store_opened;

pub(in super::super) fn left_named(
    paths: &Paths,
    state: &State,
    moving: &[(String, tisty_core::model::DocId)],
    up: Option<tisty_core::model::DocId>,
) -> Vec<(String, String)> {
    let up = match up {
        Some(one) => one,
        None => return Vec::new(),
    };
    moving
        .iter()
        .filter_map(|(which, id)| {
            let was = state.docs.get(id)?.page_of?;
            if was == up {
                return None;
            }
            let parent = state.docs.get(&was)?;
            let body = docs::read(&paths.docs(), &parent.file).ok()?;
            refs::papers(&body)
                .contains(which)
                .then(|| (parent.file.clone(), which.clone()))
        })
        .collect()
}

/// Hanging says where a page belongs, and a page nothing names has no place to be read in, so the
/// lines of the ones that have none are written together rather than one write each.
pub(in super::super) fn named_at_end(
    paths: &Paths,
    state: &State,
    store: &mut Store,
    up: tisty_core::model::DocId,
    which: &[String],
) -> Result<(Vec<String>, bool), Refused> {
    let Some(parent) = state.docs.get(&up) else {
        return Ok((Vec::new(), false));
    };
    let held: Vec<&str> = which.iter().map(String::as_str).collect();
    match docs::name_at_end(
        &paths.docs(),
        &store_opened::writing(paths),
        &parent.file,
        &held,
    )
    .map_err(hitch)?
    {
        // Hanging gives the page a key of its own, and where it is read comes from the text. A
        // book that already names it has nothing written in it, so nothing would bring the two
        // back together unless the settling runs anyway.
        docs::Naming::Nothing => {
            if let Ok(body) = docs::read(&paths.docs(), &parent.file) {
                reread(state, store, &parent.file, &body)?;
            }
            Ok((Vec::new(), false))
        }
        docs::Naming::Fenced => Ok((Vec::new(), true)),
        docs::Naming::WouldRename => Err(Refused::Tool(format!(
            "a line at the end of {} would become the first thing it says, and a document takes \
             its title from that, so it would be renamed. Write something above it first.",
            doc_named(state, &parent.file)
        ))),
        docs::Naming::Wrote { named, whole } => {
            retold(state, store, &parent.file, &whole)?;
            Ok((named, false))
        }
    }
}

pub(in super::super) fn where_said(state: &State, spot: Spot) -> String {
    match spot.anchor() {
        Some(one) => format!("{} {}", spot.said(), doc_named(state, one)),
        None => spot.said().to_string(),
    }
}

pub(in super::super) fn beside_ready(
    paths: &Paths,
    state: &State,
    up: tisty_core::model::DocId,
    which: &str,
    spot: Spot,
) -> Result<(), Refused> {
    let Some(parent) = state.docs.get(&up) else {
        return Err(Refused::Tool(
            "the document that holds this page is not here any more.".into(),
        ));
    };
    let body = docs::read(&paths.docs(), &parent.file).map_err(hitch)?;
    let held: Vec<String> = body.lines().map(str::to_string).collect();
    if let Some(at) = line_of(&held, which)
        && !card_alone(&held[at], which)
    {
        return Err(carried_off(state, &parent.file, which, at, &held[at]));
    }

    let Some(anchor) = spot.anchor() else {
        return Ok(());
    };

    let Some(mark) = named_document(state, anchor) else {
        return Err(Refused::Tool(no_document_by_that_id(state, anchor)));
    };
    if mark.page_of != Some(up) {
        return Err(Refused::Tool(format!(
            "{} is not a page of {}, so it says nothing about where this one goes. \
             Its card from `workspace_read` (`view: \"card\"`) lists the pages in the order they \
             are read, and says which of them no line names.",
            doc_named(state, anchor),
            doc_named(state, &parent.file)
        )));
    }
    if mark.file == which {
        return Err(Refused::Tool(
            "a page cannot be placed before or after itself. Name another page of the same \
             document, or send `position` as \"first\" or \"last\"."
                .into(),
        ));
    }
    let Some(sits) = line_of(&held, anchor) else {
        return Err(Refused::Tool(format!(
            "{} is a page of {}, but no line in it names {}, so there is nothing to place this \
             one beside. Send `position` as \"first\" or \"last\" instead, and the line is written \
             without an anchor.",
            doc_named(state, anchor),
            doc_named(state, &parent.file),
            doc_named(state, anchor)
        )));
    };
    if !card_alone(&held[sits], anchor) {
        return Err(Refused::Tool(format!(
            "line {} of {} names {} in the middle of something else: {:?}. A page is placed \
             beside a line that names one page and nothing more, so that writing beside it \
             cannot break what that line is part of. Name a page whose line stands on its own.",
            sits + 1,
            doc_named(state, &parent.file),
            doc_named(state, anchor),
            held[sits].trim()
        )));
    }
    let _ = sits;
    Ok(())
}

pub(in super::super) fn placed(
    paths: &Paths,
    state: &State,
    store: &mut Store,
    up: tisty_core::model::DocId,
    which: &str,
    spot: Spot,
) -> Result<(), Refused> {
    let Some(parent) = state.docs.get(&up) else {
        return Err(Refused::Tool(
            "the document that holds this page is not here any more.".into(),
        ));
    };
    let body = docs::read(&paths.docs(), &parent.file).map_err(hitch)?;
    let print = attach::printed(body.as_bytes());
    let title = docs::read(&paths.docs(), which)
        .map(|one| docs::titled(&one))
        .unwrap_or_default();
    if let Some(said) = card_moved(&body, which, &title, spot)
        && docs::titled(&said) != docs::titled(&body)
    {
        return Err(Refused::Tool(format!(
            "putting it there would make its line the first thing {} says, and a document takes \
             its title from what it says first, so {} would be renamed. Put this page after \
             another one instead.",
            doc_named(state, &parent.file),
            doc_named(state, &parent.file)
        )));
    }
    let Some(whole) = card_moved(&body, which, &title, spot) else {
        return Err(Refused::Tool(format!(
            "no line of {} names {} any more, so there was nowhere to put this one.",
            doc_named(state, &parent.file),
            doc_named(state, spot.anchor().unwrap_or_default())
        )));
    };
    match docs::rewrite(
        &paths.docs(),
        &store_opened::writing(paths),
        &parent.file,
        &whole,
        &print,
    )
    .map_err(hitch)?
    {
        docs::Rewrite::Moved => Err(Refused::Tool(format!(
            "{} was written by somebody else in the same moment, so its line was left where it \
             was. Read it again and say where the page goes.",
            doc_named(state, &parent.file)
        ))),
        docs::Rewrite::Made { whole, .. } => {
            retold(state, store, &parent.file, &whole)?;
            Ok(())
        }
    }
}
