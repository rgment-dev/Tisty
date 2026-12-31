use serde_json::{Value, json};
use tisty_core::api::documents::{attach, docs};
use tisty_core::api::links::refs;
use tisty_core::api::tasks::{stages, task_docs};
use tisty_core::{Paths, State};

use super::super::{highlights, outward, tongues, versions};
use super::parts::{Reading, by_parts};
use crate::mcp::documents::guards::plugin_kinds;
use crate::mcp::documents::ideas;
use crate::mcp::documents::named::{named_as, up_named, written_name, written_title};
use crate::mcp::kept::agent_files::ELSEWHERE;
use crate::mcp::kept::asked::text;
use crate::mcp::kept::doc_names::named_doc;
use crate::mcp::kept::folders::trail;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::mistaken::no_document_called;
use crate::mcp::kept::prints::same_print;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::shown::when;
use crate::mcp::kept::sights::in_sight;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::told;
use crate::mcp::kept::{agent_files, sights};

pub(in crate::mcp) fn read_doc(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    read_as_asked(paths, args, Guide::Told)
}

pub(in crate::mcp) fn read_as_resource(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    read_as_asked(paths, args, Guide::Apart)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Guide {
    Told,
    Apart,
}

fn read_as_asked(paths: &Paths, args: &Value, guide: Guide) -> Result<Value, Refused> {
    let Some(which) = text(args, "doc") else {
        return Err(Refused::Tool(
            "reading a document needs its `doc` name.".into(),
        ));
    };
    let past = versions::Asked::of(args)?;
    let (state, store) = opened(paths)?;
    let which = match past {
        Some(_) => versions::page_or_doc(&state, &which)?,
        None => which,
    };
    let Some(kept) = state.docs.values().find(|one| one.file == which) else {
        return Err(Refused::Missing(no_document_called(&state, &which)));
    };
    in_sight(&state, kept, &which)?;
    if past.is_some() {
        versions::past_in_reach(paths, &state, kept)?;
    }
    match past {
        Some(versions::Asked::List) => {
            return versions::listed(paths, &state, &store, kept, args);
        }
        Some(versions::Asked::One(asked)) => {
            return versions::read(paths, &state, &store, kept, &asked, args);
        }
        None => {}
    }
    let folder = kept.folder.map(|at| trail(&state, at));
    let body = docs::read(&paths.docs(), &which).map_err(hitch)?;
    let print = attach::printed(body.as_bytes());
    let body = boxes_as_its_steps(&state, kept, &which, body);
    let held = text(args, "print").filter(|_| !carried_on(args));
    let pages: Vec<String> = state
        .pages_read(kept.id, &body)
        .iter()
        .map(|one| one.file.clone())
        .collect();
    let away = state.held_away(kept);

    let mut kept_of = serde_json::Map::new();
    kept_of.insert("doc".into(), json!(which));
    kept_of.insert("title".into(), json!(written_title(&state, &which, &body)));
    kept_of.insert("chars".into(), json!(body.chars().count()));
    kept_of.insert("lines".into(), json!(body.lines().count()));
    kept_of.insert("print".into(), json!(print));
    if let Some(folder) = folder {
        kept_of.insert("folder".into(), json!(folder));
    }
    if let Some(up) = kept.page_of.and_then(|up| named_doc(&state, up)) {
        kept_of.insert("page_of".into(), json!(up));
    }
    tongues::tongued_into(&state, kept, &mut kept_of);
    if !pages.is_empty() {
        kept_of.insert("pages".into(), json!(pages));
        let held = state.pages_read(kept.id, &body);
        let told_of = refs::papers(&body);
        let adrift: Vec<String> = held
            .iter()
            .filter(|one| !told_of.contains(&one.file))
            .map(|one| one.file.clone())
            .collect();
        if !adrift.is_empty() {
            kept_of.insert("pages_loose".into(), json!(adrift));
        }
        let shelved: Vec<String> = held
            .iter()
            .filter(|one| one.archived)
            .map(|one| one.file.clone())
            .collect();
        if !shelved.is_empty() {
            kept_of.insert("pages_archived".into(), json!(shelved));
        }
        let marked: Vec<String> = held
            .iter()
            .filter(|one| one.flagged.is_some() && !state.held_away(one))
            .map(|one| one.file.clone())
            .collect();
        if !marked.is_empty() {
            kept_of.insert("pages_flagged".into(), json!(marked));
        }
    }
    if away {
        kept_of.insert("archived".into(), json!(true));
    }
    if state.shut(kept.id) {
        kept_of.insert("locked".into(), json!(true));
    }
    if let Some(mark) = &kept.flagged {
        kept_of.insert(
            "flagged".into(),
            json!({
                "at": mark.at.to_string(),
                "said": mark.body,
                "reason": mark.reason,
                "instead": mark.instead,
            }),
        );
    }
    if let Some(done) = &kept.compacted {
        kept_of.insert(
            "compacted".into(),
            json!({ "at": done.at.to_string(), "via": done.via }),
        );
    }

    let standing = match (away, kept.flagged.as_ref()) {
        (true, _) => Some(away_words(&state, kept)),
        (false, Some(mark)) => Some(format!(
            "An assistant marked this as one that has had its day on {}: {}",
            when(mark.at),
            mark.body
        )),
        (false, None) => None,
    };
    let stale = held.as_deref().is_some_and(|one| !same_print(one, &print));
    if held.is_some() && !stale && !asks_a_part(args) {
        return Ok(unchanged(&state, kept, &which, &body, &print, standing));
    }
    if stale {
        kept_of.insert("changed".into(), json!(true));
    }
    let guided = match from_the_top(args) {
        true => plugin_kinds::guide_of(paths, &state, kept, &body),
        false => None,
    };
    if let Some(guided) = &guided {
        kept_of.insert("plugin_guide".into(), guided.clone());
    }
    if outward::asked(args)? {
        let named = match written_title(&state, &which, &body).is_empty() {
            true => "This document".to_string(),
            false => written_name(&state, &which, &body),
        };
        return outward::carried(&body, &named, standing, &pages, kept_of);
    }
    let warned = match &standing {
        Some(standing) => {
            kept_of.insert("notice".into(), json!(standing));
            format!("({standing})\n\n")
        }
        None => String::new(),
    };
    let warned = match stale {
        true => format!(
            "{warned}(It was written since the print you sent, so here it is as it reads now.)\n\n"
        ),
        false => warned,
    };
    let warned = match state.proposals.get(&kept.id) {
        Some(waiting) => {
            kept_of.insert("proposal".into(), agent_files::shown(waiting));
            format!("{warned}({})\n\n", agent_files::waits(paths))
        }
        None => warned,
    };
    let warned = match agent_files::other_computer(paths, &state, kept)? {
        Some(computer) => {
            kept_of.insert("of_computer".into(), json!(computer));
            kept_of.insert("read_as".into(), json!(ELSEWHERE));
            format!("{warned}({})\n\n", ELSEWHERE)
        }
        None => warned,
    };
    let warned = match sights::is_sheet(&body) {
        true => format!(
            "{warned}{}\n\n",
            ideas::about_sheet(kept, &body, &mut kept_of)
        ),
        false => warned,
    };
    if highlights::asked(args)? {
        let title = written_title(&state, &which, &body);
        let named = named_as(&state, &which, &title);
        return highlights::answered(
            &body,
            args,
            &named,
            &warned,
            kept_of,
            kept.task_of.is_some(),
        );
    }
    let warned = match guided.as_ref().and_then(|one| one["said"].as_str()) {
        Some(line) if guide == Guide::Told => format!("{warned}({line})\n\n"),
        _ => warned,
    };

    by_parts(
        Reading {
            body: &body,
            title: written_title(&state, &which, &body),
            warned,
            past: false,
        },
        args,
        kept_of,
    )
}

// A task read in layers no longer brings its page, so its page read alone ticks its boxes as the task's read did,
// adding no line, so the lines it numbers are the stored file's.
fn boxes_as_its_steps(
    state: &State,
    kept: &tisty_core::model::Kept,
    which: &str,
    body: String,
) -> String {
    let task = kept
        .task_of
        .and_then(|_| task_docs::behind(state).get(which).copied())
        .and_then(|owner| state.tasks.get(&owner))
        .filter(|task| task.read_in_layers());
    match task {
        Some(task) => stages::ticked_in_place(task, &body),
        None => body,
    }
}

fn away_words(state: &State, kept: &tisty_core::model::Kept) -> String {
    if state.closed_with_its_task(kept) {
        return "This is the page of a closed task, put away with it".to_string();
    }
    match (
        kept.archived,
        kept.page_of.and_then(|up| up_named(state, up)),
    ) {
        (true, Some(up)) => format!("This page is put away on its own, inside {up}"),
        (true, None) => "This document is put away".to_string(),
        (false, Some(up)) => format!("This page is in the archive with {up}, which holds it"),
        (false, None) => {
            "This document is in the archive with the folder that holds it".to_string()
        }
    }
}

fn unchanged(
    state: &State,
    kept: &tisty_core::model::Kept,
    which: &str,
    body: &str,
    print: &str,
    standing: Option<String>,
) -> Value {
    let since = kept
        .wrote
        .map(|at| format!(", {}", when(at)))
        .unwrap_or_default();
    let title = written_title(state, which, body);
    let mut said = json!({ "doc": which, "title": title, "print": print, "unchanged": true });
    let notice = match standing {
        Some(standing) => {
            said["notice"] = json!(standing);
            format!(" ({standing})")
        }
        None => String::new(),
    };
    told(
        format!(
            "{} reads as it did at that print: unchanged since it was last written{since}.{notice} \
             If you do not hold its text, read it again without `print`.",
            named_as(state, which, &title)
        ),
        said,
    )
}

// Only a read of the whole is known to be what the agent holds; a part may be one it never read.
fn asks_a_part(args: &Value) -> bool {
    ["section", "from", "to", "chars", "cursor", "marks", "as"]
        .iter()
        .any(|key| args.get(*key).is_some())
}

fn from_the_top(args: &Value) -> bool {
    !["section", "from", "to", "marks"]
        .iter()
        .any(|key| args.get(*key).is_some())
        && args.get("cursor").and_then(Value::as_u64).unwrap_or(1) <= 1
}

fn carried_on(args: &Value) -> bool {
    args.get("chars").is_some() && args.get("cursor").and_then(Value::as_u64).unwrap_or(1) > 1
}
