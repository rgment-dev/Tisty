use serde_json::{Value, json};

use super::super::in_tables::{Celled, a_table_s_cells, in_a_table};
use super::super::{named_anew, widened_print};
use super::own_words::still_speaks;
use super::passages::{first_title, holds_together};
use crate::mcp::documents::echoed::with_echo;
use crate::mcp::documents::loose::{left_loose, loose_words, named_twice, twice_words};
use crate::mcp::documents::named::{link_for_the_person, written_name, written_title};
use crate::mcp::documents::told::{UNSETTLED, retold};
use crate::mcp::documents::{guards, ideas};
use crate::mcp::kept::asked::text;
use crate::mcp::kept::doc_names::doc_named;
use crate::mcp::kept::doc_placed::for_the_person;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::parting::nothing_between;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::sectioned::takes_the_heading_s_place;
use crate::mcp::kept::shown::grew;
use crate::mcp::kept::telling::told;
use crate::mcp::kept::{prints, sectioned, store_opened};
use tisty_core::api::documents::attach;
use tisty_core::api::documents::docs;
use tisty_core::{Paths, State, Store};

enum Placed {
    Lines(usize, usize),
    Section {
        at: usize,
        was: String,
        now: String,
        lines: (usize, usize),
    },
}

impl Placed {
    fn said(&self) -> String {
        match self {
            Self::Lines(from, to) => format!("lines {from} to {to}"),
            Self::Section {
                at,
                was,
                now,
                lines: (from, to),
            } => match was == now {
                true => format!("what sits under \"{was}\" (section {at}, lines {from} to {to})"),
                false => format!(
                    "section {at} (lines {from} to {to}, its heading renamed \"{was}\" to \"{now}\")"
                ),
            },
        }
    }

    fn shown(&self) -> Option<Value> {
        let Self::Section { at, was, now, .. } = self else {
            return None;
        };
        Some(match was == now {
            true => json!({ "at": at, "title": now }),
            false => json!({ "at": at, "title": now, "was": was }),
        })
    }
}

/// An edit that names where rather than what has no text to anchor on, so the print stands in.
pub(in super::super) fn in_its_place(
    paths: &Paths,
    state: &State,
    store: &mut Store,
    which: &str,
    args: &Value,
    new: &str,
) -> Result<Value, Refused> {
    let named = doc_named(state, which);
    let Some(print) = text(args, "print") else {
        return Err(Refused::Tool(
            "an edit that names a place rather than a passage needs the `print` the document read \
             at, since there is no text to recognise it by. Its card from `workspace_read` \
             (`view: \"card\"`) hands it back."
                .into(),
        ));
    };
    let body = docs::read(&paths.docs(), which).map_err(hitch)?;
    let print = widened_print(paths, which, &print);
    let last = body.lines().count().max(1);
    let section = sectioned::asked(&body, args)?;
    if let Some(section) = &section
        && !section.by_title
        && prints::moved_under(which, &print)
    {
        return Err(sectioned::moved_under_you(&named, section));
    }

    let (from, to) = match &section {
        Some(section) => docs::section_lines(&body, section.at)
            .ok_or_else(|| Refused::Tool(format!("{named} has no section {}.", section.at)))?,
        None => {
            let from = args
                .get("from")
                .and_then(Value::as_u64)
                .map(|one| one as usize)
                .unwrap_or(1)
                .max(1);
            let to = args
                .get("to")
                .and_then(Value::as_u64)
                .map(|one| one as usize)
                .unwrap_or(last)
                .min(last);
            if from > to {
                return Err(nothing_between(from, to, last));
            }
            (from, to)
        }
    };

    if from <= 1 && to >= last {
        return Err(Refused::Tool(format!(
            "that names the whole of {named}, which `doc_edit` (`mode: \"patch\"`) will not take: \
             a passage it cannot tell from the document is a rewrite wearing an edit's clothes. \
             Nothing was changed. Name the part that differs, or replace the body with `doc_edit` \
             (`mode: \"rewrite\"`)."
        )));
    }

    // `edit_doc` already turned it into Tisty's words, or kept it as sent inside a fence.
    let new = new.replace('\r', "");
    let tail = match new.is_empty() || new.ends_with('\n') {
        true => new,
        false => format!("{new}\n"),
    };
    let even_if_shorter = args.get("even_if_shorter").and_then(Value::as_bool) == Some(true);
    if let Some(section) = &section
        && !even_if_shorter
    {
        let gone = sectioned::taken_out(&body, from, to, &tail);
        if !gone.is_empty() {
            return Err(sectioned::takes_them_out(&named, section, &gone));
        }
    }
    // A section's heading, and the blank lines under it, stay unless what is sent brings a heading.
    let said: Vec<&str> = body.lines().collect();
    let heading = said.get(from - 1).copied().unwrap_or_default();
    let retitled = takes_the_heading_s_place(&tail, heading);
    let place = match &section {
        Some(section) => Placed::Section {
            at: section.at,
            was: section.title.clone(),
            now: match retitled {
                true => first_title(&tail).unwrap_or_else(|| section.title.clone()),
                false => section.title.clone(),
            },
            lines: (from, to),
        },
        None => Placed::Lines(from, to),
    };
    let from = match section.is_some() && !retitled {
        true => (from + 1..=to)
            .find(|at| !said[at - 1].trim().is_empty())
            .unwrap_or(to + 1),
        false => from,
    };
    let (head, rest) = (
        docs::lines_between(&body, 1, from - 1),
        docs::lines_between(&body, to + 1, last),
    );
    if !holds_together(&body, &head, &rest) {
        return Err(Refused::Tool(format!(
            "lines {from} to {to} could not be cut out of {named} cleanly, so nothing was \
             written. Read it again and name the passage."
        )));
    }
    let whole = format!("{head}{tail}{rest}");
    if let Some(nth) = in_a_table(&body, head.len(), body.len() - rest.len()) {
        return Err(a_table_s_cells(
            &named,
            &Celled {
                doc: which,
                before: &body,
                after: &whole,
                nth,
            },
        ));
    }

    still_speaks(&body, &whole)?;
    ideas::keeps_every_idea(state, which, &body, &whole)?;
    guards::body_kept(paths, &body, &whole)?;

    match docs::rewrite(
        &paths.docs(),
        &store_opened::writing(paths),
        which,
        &whole,
        &print,
    )
    .map_err(hitch)?
    {
        docs::Rewrite::Moved => Err(Refused::Tool(format!(
            "{named} does not read as it did when you took that print, so line {from} is no \
             longer where you left it and nothing was changed. Ask `workspace_read` (`view: \
             \"card\"`) for its card, where the passage sits now."
        ))),
        docs::Rewrite::Made { whole, .. } => {
            let loose = left_loose(state, which, &body, &whole);
            let twice = named_twice(state, which, &whole);
            let settled = retold(state, store, which, &whole).is_ok();
            let anew = named_anew(paths, state, store, which, &whole);
            let mut kept = json!({
                "for_the_person": for_the_person(state, which, &written_title(state, which, &whole)),
                "link_for_the_person": link_for_the_person(state, which, &written_title(state, which, &whole)),
                "doc": which,
                "title": written_title(state, which, &whole),
                "chars": whole.chars().count(),
                "lines": whole.lines().count(),
                "grew": grew(&body, &whole),
                "loose": loose,
                "print": attach::printed(whole.as_bytes()),
            });
            if let Some(section) = place.shown() {
                kept["section"] = section;
            }
            Ok(told(
                format!(
                    "Changed {} of {}. What it was is kept in its history \
                     on this machine: `doc_edit` (`mode: \"restore\"`) puts it back.{}{}{}",
                    place.said(),
                    written_name(state, which, &whole),
                    loose_words(state, &loose),
                    twice_words(state, &twice) + &anew,
                    if settled { "" } else { UNSETTLED }
                ),
                with_echo(kept, args, &body, &whole),
            ))
        }
    }
}
