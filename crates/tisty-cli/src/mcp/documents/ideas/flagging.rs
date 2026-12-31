use serde_json::{Value, json};
use tisty_core::api::links::brainstorm;
use tisty_core::event::{Flag, Idea};
use tisty_core::model::Kept;
use tisty_core::{Op, Paths, Pen, State};

use super::idea_names::{named_idea, names_an_idea};
use super::sheet_named;
use crate::mcp::documents::papers::flagging;
use crate::mcp::kept::asked::text;
use crate::mcp::kept::doc_names::doc_named;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::shown::when;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::{speaking_through, told};

pub(in crate::mcp) fn flag_ideas(
    paths: &Paths,
    args: &Value,
    many: &[String],
    listed: bool,
    body: String,
    reason: Option<String>,
) -> Result<Value, Refused> {
    let (state, mut store) = opened(paths)?;
    let first = many
        .iter()
        .find_map(|one| named_idea(one))
        .map_or_else(String::new, |(doc, _)| doc.to_string());
    let Some((kept, sheet_body)) = sheet_named(paths, &state, &first) else {
        return Err(Refused::Tool(format!(
            "{first:?} is not the Ideas sheet, so `{first}#` and a heading names no idea. Ideas are \
             named by the sheet's id: `workspace_resume` gives it. A document is marked by its \
             id alone. Nothing was marked."
        )));
    };
    let named = doc_named(&state, &kept.file);
    let on = brainstorm::ideas_on(&sheet_body);
    let mut marking: Vec<Idea> = Vec::new();
    let mut already: Vec<Idea> = Vec::new();
    for which in many {
        let idea = idea_on(&on, &kept.file, &named, which)?;
        match kept.ideas_flagged.iter().find(|one| one.idea == idea) {
            Some(had) if !listed => {
                return Err(Refused::Tool(format!(
                    "«{}» on {named} was already marked on {}, and the person has not looked yet. \
                     Marking it again would only say the same thing twice.",
                    idea.text,
                    when(had.mark.at)
                )));
            }
            Some(_) => already.push(idea),
            None if !marking.contains(&idea) => marking.push(idea),
            None => {}
        }
    }
    let instead = instead_of(&state, args, reason.as_deref(), &on, kept, &named, many)?;
    let at = jiff::Timestamp::now();
    let me = store.device().clone();
    let ops: Vec<Op> = marking
        .iter()
        .map(|idea| Op::IdeaFlag {
            id: kept.id,
            idea: idea.clone(),
            d: Flag::new(body.clone())
                .said_by(at, me.clone())
                .through(speaking_through())
                .because(reason.clone(), instead.clone()),
        })
        .collect();
    if !ops.is_empty() {
        store.write_batch(ops).map_err(hitch)?;
    }
    let quoted = |ideas: &[Idea]| {
        ideas
            .iter()
            .map(|one| format!("«{}»", one.text))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let skipped = match already.is_empty() {
        true => String::new(),
        false => format!(
            " Already marked and waiting for the person, so left as they were: {}.",
            quoted(&already)
        ),
    };
    let said = match marking.is_empty() {
        true => format!("Nothing new was marked.{skipped}"),
        false => format!(
            "Marked {} on {named} as {}. Untouched, each still reads the same: the person sees \
             the mark on the note, and deleting it or taking the mark off are theirs{}.{skipped}",
            quoted(&marking),
            reason_said(
                &state,
                &on,
                &kept.file,
                reason.as_deref(),
                instead.as_deref()
            ),
            match marking.len() {
                1 => "",
                _ => " — one click settles them all",
            }
        ),
    };
    Ok(told(
        said,
        json!({
            "doc": kept.file,
            "ideas": marking.iter().map(|one| &one.heading).collect::<Vec<_>>(),
            "flagged": !marking.is_empty(),
            "reason": reason,
            "instead": instead,
            "skipped": already.iter().map(|one| &one.heading).collect::<Vec<_>>(),
        }),
    ))
}

fn idea_on(on: &[Idea], sheet: &str, named: &str, which: &str) -> Result<Idea, Refused> {
    let Some((doc, heading)) = named_idea(which) else {
        return Err(Refused::Tool(format!(
            "{which:?} is a document, and this call marks ideas: mark documents in a call of \
             their own. Nothing was marked."
        )));
    };
    if doc != sheet {
        return Err(Refused::Tool(format!(
            "{which:?} names an idea of {doc:?}, but ideas live on the Ideas sheet, {named}: name each \
             as `{sheet}#` and its heading. Nothing was marked."
        )));
    }
    let found: Vec<&Idea> = on.iter().filter(|one| one.heading == heading).collect();
    match found.as_slice() {
        [one] => Ok((*one).clone()),
        [] => Err(Refused::Tool(format!(
            "no idea on {named} is headed {heading:?}. `workspace_read` it: an idea's heading is \
             the words after `[!IDEA]` on its first line. Nothing was marked."
        ))),
        _ => Err(Refused::Tool(format!(
            "{} ideas on {named} are headed {heading:?}, so a mark would be a guess. Ask the \
             person which one they mean. Nothing was marked.",
            found.len()
        ))),
    }
}

fn instead_of(
    state: &State,
    args: &Value,
    reason: Option<&str>,
    on: &[Idea],
    kept: &Kept,
    named: &str,
    many: &[String],
) -> Result<Option<String>, Refused> {
    let Some(instead) = text(args, "instead") else {
        return match reason.is_some_and(tisty_core::model::reason_points_elsewhere) {
            true => Err(Refused::Tool(format!(
                "an idea marked {} points at what holds it now: send `instead`, the id of that \
                 document or task, or `{}#` and the heading of the idea it repeats.",
                reason.unwrap_or_default(),
                kept.file
            ))),
            false => Ok(None),
        };
    };
    if names_an_idea(&instead) {
        let bare = |one: &str| named_idea(one).map(|(doc, heading)| format!("{doc}#{heading}"));
        if many.iter().any(|one| bare(one) == bare(&instead)) {
            return Err(Refused::Tool(
                "`instead` names one of the ideas being marked; it has to be the one that stays."
                    .into(),
            ));
        }
        idea_on(on, &kept.file, named, &instead)?;
        return Ok(Some(bare(&instead).unwrap_or(instead)));
    }
    flagging::instead_of(state, args, reason, many).map(|_| Some(instead))
}

fn reason_said(
    state: &State,
    on: &[Idea],
    sheet: &str,
    reason: Option<&str>,
    instead: Option<&str>,
) -> String {
    let idea = instead
        .and_then(named_idea)
        .filter(|(doc, _)| *doc == sheet)
        .and_then(|(_, heading)| on.iter().find(|one| one.heading == heading));
    match (reason, idea) {
        (Some("duplicate_of"), Some(one)) => format!("a duplicate of the idea «{}»", one.text),
        _ => flagging::reason_said(state, reason, instead),
    }
}
