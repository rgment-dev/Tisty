use serde_json::{Value, json};
use tisty_core::api::documents::{attach, docs};
use tisty_core::{Paths, State, Store};

use super::super::put_away;
use crate::mcp::documents::cards::{card_alone, carried_off, line_of};
use crate::mcp::documents::guards::plugin_kinds;
use crate::mcp::documents::named::named_all;
use crate::mcp::documents::told::retold;
use crate::mcp::kept::asked::{strings, text};
use crate::mcp::kept::doc_names::doc_named;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::mistaken::{named_document, no_document_by_that_id};
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::store_opened;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::told;

pub(in super::super) fn in_this_order(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let order = strings(args, "order")?;
    if let Some(also) = ["doc", "after", "before", "at"]
        .into_iter()
        .find(|key| args.get(*key).is_some_and(|one| !one.is_null()))
    {
        let shown = match also {
            "doc" => "docs",
            "at" => "position",
            other => other,
        };
        return Err(Refused::Tool(format!(
            "`order` says where every page it names goes, so it takes no `{shown}`: one call \
             says an order, another puts one page somewhere. Send them apart."
        )));
    }
    if order.len() < 2 {
        return Err(Refused::Tool(format!(
            "`order` is the pages in the order they are to be read, and {} names no order at \
             all. Two or more, or nothing to do.",
            match order.len() {
                0 => "an empty list",
                _ => "one page",
            }
        )));
    }
    let mut seen = std::collections::BTreeSet::new();
    if let Some(twice) = order.iter().find(|one| !seen.insert((*one).clone())) {
        return Err(Refused::Tool(format!(
            "`order` names {twice:?} twice, and a page is read in one place. Send it once."
        )));
    }
    let Some(said) = text(args, "page_of") else {
        return Err(Refused::Tool(
            "`order` says how the pages of one document are read, so it needs `parent`.".into(),
        ));
    };
    let (state, mut store) = opened(paths)?;
    let Some(up) = named_document(&state, &said) else {
        return Err(Refused::Tool(no_document_by_that_id(&state, &said)));
    };
    if state.shut(up.id) {
        return Err(Refused::Tool(format!(
            "{said} is locked, and ordering its pages writes in it. Ask the person to unlock it \
             first."
        )));
    }
    if state.held_away(up) {
        return Err(put_away(&state, up, &doc_named(&state, &said)));
    }
    plugin_kinds::not_shut(paths, &state, &up.file)?;
    let over = up.id;
    ordered(paths, &state, &mut store, over, &order)?;
    Ok(told(
        format!(
            "Read in that order now, in {}: {}. What it said before is kept in its history \
             on this machine: `doc_edit` (`mode: \"restore\"`) puts it back.",
            doc_named(&state, &said),
            named_all(&state, &order)
        ),
        json!({ "doc": order, "page_of": said }),
    ))
}

fn ordered(
    paths: &Paths,
    state: &State,
    store: &mut Store,
    up: tisty_core::model::DocId,
    order: &[String],
) -> Result<(), Refused> {
    let Some(parent) = state.docs.get(&up) else {
        return Err(Refused::Tool(
            "the document that holds these pages is not here any more.".into(),
        ));
    };
    let body = docs::read(&paths.docs(), &parent.file).map_err(hitch)?;
    let held: Vec<String> = body.lines().map(str::to_string).collect();
    for id in order {
        let Some(page) = state.docs.values().find(|one| one.file == *id) else {
            return Err(Refused::Tool(no_document_by_that_id(state, id)));
        };
        if page.page_of != Some(up) {
            return Err(Refused::Tool(format!(
                "{} is not a page of {}, so it has no place in its order. Hang it there \
                 first with `doc_organize` (`action: \"add_page\"`, `parent`), then say the order.",
                doc_named(state, id),
                doc_named(state, &parent.file)
            )));
        }
        let Some(at) = line_of(&held, id) else {
            return Err(Refused::Tool(format!(
                "no line of {} names {}, so there is no place of its own to move it between. \
                 Give it one with `after`, `before` or `position`, and then order them.",
                doc_named(state, &parent.file),
                doc_named(state, id)
            )));
        };
        if !card_alone(&held[at], id) {
            return Err(carried_off(state, &parent.file, id, at, &held[at]));
        }
    }
    let print = attach::printed(body.as_bytes());
    let Some(whole) = cards_ordered(&body, order) else {
        return Err(Refused::Tool(
            "the lines naming those pages are not all there to move between. Ask \
             `workspace_read` (`view: \"card\"`) with `doc` which pages this document names, and \
             order those."
                .to_string(),
        ));
    };
    if renamed(&body, &whole) {
        return Err(Refused::Tool(format!(
            "that order would make another page's line the first thing {} says, and a document \
             takes its title from that, so it would be renamed. Write something above them \
             first.",
            doc_named(state, &parent.file)
        )));
    }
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
            "{} was written by somebody else in the same moment, so nothing was reordered. Read \
             it again and say the order.",
            doc_named(state, &parent.file)
        ))),
        docs::Rewrite::Made { whole, .. } => {
            retold(state, store, &parent.file, &whole)?;
            Ok(())
        }
    }
}

fn renamed(was: &str, now: &str) -> bool {
    docs::titled(was) != docs::titled(now)
}

fn cards_ordered(body: &str, order: &[String]) -> Option<String> {
    let ending = match body.contains("\r\n") {
        true => "\r\n",
        false => "\n",
    };
    let mut lines: Vec<String> = body.lines().map(str::to_string).collect();
    let mut slots: Vec<usize> = Vec::with_capacity(order.len());
    for id in order {
        let at = line_of(&lines, id)?;
        if !card_alone(&lines[at], id) {
            return None;
        }
        slots.push(at);
    }
    let held: Vec<String> = slots.iter().map(|at| lines[*at].clone()).collect();
    let mut places = slots;
    places.sort_unstable();
    for (place, line) in places.iter().zip(&held) {
        lines[*place] = line.clone();
    }
    let mut out = lines.join(ending);
    if !out.ends_with('\n') {
        out.push_str(ending);
    }
    Some(out)
}
