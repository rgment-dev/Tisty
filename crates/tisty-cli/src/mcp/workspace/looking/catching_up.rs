use serde_json::{Value, json};
use tisty_core::model::Task;
use tisty_core::{Paths, State};

use super::super::brain::project;
use super::super::pressing::{name_pressing, pressed, pressing, tallied};
use super::at_a_glance::{
    at_hand, counted_tags, newest_docs, newest_told, open_by_list, said_done_waiting,
};
use super::moves_told::{cursor_head, moved_by, moved_from, moved_head, window_cursor};
use crate::mcp::kept::asked::text;
use crate::mcp::kept::folders::trail;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::naming_tasks::{list_of, named_task};
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::shown::when;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::told;
use crate::mcp::kept::{each, lists};
use crate::mcp::tasks::left_open;
use crate::mcp::workspace::resuming::{
    Asked, Heard, LEFT_NAMED, LeftOff, Since, Window, ended_task, last_task, left_off, looks_now,
    moved_since, seen_whole,
};

// `full` on a large mother spends the context its index and one `ref` would have saved.
const LAYERED_FIRST: &str = "`workspace_read` it without `full`: its index first, then the `ref` \
                             of the step you take up.";

pub(in crate::mcp) fn catch_up(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let (state, store) = opened(paths)?;
    let today = jiff::ZonedDateTime::now().date();

    let listed = lists::open_by_name(&state);
    let named: Vec<&str> = listed.iter().map(|(name, _)| *name).collect();

    let mut folders: Vec<String> = state
        .folders
        .keys()
        .filter(|id| !state.folder_away(**id) && state.shows_folder(**id))
        .map(|id| trail(&state, *id))
        .collect();
    folders.sort();

    let tags = counted_tags(&state);

    let log = store.read_all().map_err(hitch)?;
    let head = cursor_head(&log);

    let mut kept = serde_json::Map::new();
    kept.insert("lists".into(), json!(named));
    if !folders.is_empty() {
        kept.insert(
            "folders".into(),
            json!(folders.iter().take(AT_A_GLANCE).collect::<Vec<_>>()),
        );
    }
    if folders.len() > AT_A_GLANCE {
        kept.insert("folders_more".into(), json!(folders.len() - AT_A_GLANCE));
    }
    if !tags.is_empty() {
        kept.insert(
            "tags".into(),
            json!(
                tags.iter()
                    .take(TAGS_AT_A_GLANCE)
                    .map(|(one, times)| json!({ "tag": one, "times": times }))
                    .collect::<Vec<_>>()
            ),
        );
    }
    if tags.len() > TAGS_AT_A_GLANCE {
        kept.insert("tags_more".into(), json!(tags.len() - TAGS_AT_A_GLANCE));
    }
    let open = state
        .tasks
        .values()
        .filter(|one| one.is_open() && !one.folded())
        .count();
    let papers = state.papers().filter(|one| !state.held_away(one)).count();
    let pressing = pressing(&state, today);
    let tally = tallied(&pressing);
    let mut counts = json!({ "open": open, "docs": papers });
    for (how, many) in &tally {
        counts[how] = json!(many);
    }
    kept.insert("counts".into(), counts);
    if let Some(head) = head {
        kept.insert("cursor".into(), json!(head.to_string()));
    }

    let left = left_off(
        paths,
        &state,
        log.iter().rev().filter(|one| one.device == *store.device()),
        LEFT_NAMED,
    );
    let mut said = Vec::new();
    if let Some(task) = last_task(&state, &left) {
        let on = left
            .task_at
            .map(|at| format!(", {}", when(at)))
            .unwrap_or_default();
        let progress = project::progress(paths, &state, task);
        said.push(format!(
            "Last open task an agent worked on here: {}{on}: {}.",
            named_task(&state, task),
            progress.told()
        ));
        let mut last = json!({ "id": task.id.to_string(), "title": task.title });
        progress.put(&mut last);
        last["said"] = json!(progress.how_far());
        if let Some(list) = list_of(&state, task) {
            last["list"] = json!(list);
        }
        if let Some(at) = left.task_at {
            last["at"] = json!(when(at));
        }
        if task.read_in_layers() {
            said.push(LAYERED_FIRST.into());
            last["read"] = json!(LAYERED_FIRST);
        }
        kept.insert("last".into(), last);
    } else if let Some(task) = ended_task(&state, &left) {
        let how = match &task.resolved {
            _ if task.hidden => "the person put it out of sight",
            _ if task.dropped_by_agent() => "an agent dropped it, not the person",
            _ if task.is_dropped() => "the person dropped it",
            _ if !task.is_open() => "it is closed",
            Some(said) if said.drop => {
                "an agent said it is not being done, and it waits for the person"
            }
            Some(_) => "an agent said it is done, and it waits for the person",
            None => "it is closed",
        };
        let named = match task.hidden {
            true => String::new(),
            false => format!(", {},", named_task(&state, task)),
        };
        said.push(format!(
            "The task an agent here was last on{named} is not open to pick up: {how}."
        ));
    }
    let asked = match text(args, "since") {
        None => None,
        Some(since) => Some(
            Window::read(&since, &jiff::tz::TimeZone::system()).ok_or_else(|| {
                Refused::Tool(format!(
                    "`since` has to be a `cursor` a previous `workspace_resume` handed back, an \
                     instant with its offset such as 2026-12-10T17:00:00Z, or a day such as \
                     2026-12-10, not {since:?}."
                ))
            })?,
        ),
    };
    if asked.is_none() {
        others_named(&state, &left, &mut said, &mut kept);
    }
    let since = asked
        .map(Since::Asked)
        .or_else(|| left.seen.clone().map(Since::Seen))
        .or(left.at.map(Since::At));
    let mut seen = seen_whole(&log);
    let mut heard = Heard::new();
    let mut whole = true;
    if let Some(since) = &since {
        let moved = moved_since(
            &state,
            &log,
            Asked {
                since,
                mine_too: asked.is_some(),
                seen: left.seen.clone().unwrap_or_default(),
                heard: asked.map_or_else(|| left.heard.clone(), |_| Heard::new()),
            },
            store.device(),
            today,
        );
        let by = moved_by(&moved, asked.is_some());
        let from = moved_from(
            asked,
            left.looked_at.or_else(|| since.latest()),
            &left.heard,
        );
        let cut = moved.cut();
        whole = !cut;
        let shown = moved.page;
        said.push(moved_head(&moved, asked.is_some(), &from, &by));
        if !moved.lines.is_empty() {
            said.push(moved.lines.join("\n"));
        }
        if asked.is_some() {
            said.push(REPLAY.to_string());
        }
        if let Some(cursor) = asked
            .zip(head)
            .and_then(|(window, head)| window_cursor(window, head, cut.then_some(shown)))
        {
            kept.insert("cursor".into(), json!(cursor));
        }
        if asked.is_none()
            && let Some(at) = since.latest()
        {
            kept.insert("since".into(), json!(at.to_string()));
        }
        for (key, more, shown) in [
            ("tasks", moved.tasks_more, moved.tasks),
            ("docs", moved.docs_more, moved.docs),
        ] {
            if more > 0 {
                kept.insert(format!("{key}_more"), json!(more));
            }
            if !shown.is_empty() {
                kept.insert(key.into(), json!(shown));
            }
        }
        seen = moved.seen;
        heard = moved.heard;
    }
    if asked.is_none() {
        let newest = newest_docs(&state);
        if !newest.is_empty() {
            said.push(newest_told(&newest));
            kept.insert("newest".into(), json!(newest));
        }
        said.push(format!(
            "{} list(s), {} folder(s), {} tag(s), {open} open task(s){}, {papers} document(s) \
             not archived, pages included.",
            named.len(),
            folders.len(),
            tags.len(),
            pressed(&tally),
        ));
        let inbox = (lists::inbox_named(&state), lists::open_in_the_inbox(&state));
        said.push(open_by_list(&listed, inbox));
        kept.insert(
            "open_by_list".into(),
            listed
                .iter()
                .chain([&inbox])
                .map(|(name, open)| (name.to_string(), json!(open)))
                .collect::<serde_json::Map<_, _>>()
                .into(),
        );
        if let Some(named) = name_pressing(&state, &pressing, open, today, &mut kept) {
            said.push(named);
        }
        if let Some(waiting) = said_done_waiting(&state, &mut kept) {
            said.push(waiting);
        }
        if let Some((left, sheet)) = left_open::glance(&state) {
            said.push(left);
            kept.insert("closed_with_open_records".into(), sheet);
        }
        if folders.len() > AT_A_GLANCE {
            said.push(format!(
                "Here are the first {AT_A_GLANCE} folders; `workspace_search` with `{{}}` names every one."
            ));
        }
        for (key, told, sheet) in at_hand(paths, &state, today) {
            said.push(told);
            kept.insert(key.into(), sheet);
        }
    }
    if since.is_none() {
        said.push("Next time, what moved since this call comes with it as well.".to_string());
    }
    if asked.is_none() {
        looks_now(paths, &seen, heard, whole);
    }
    if let Some(cursor) = kept.get("cursor").and_then(Value::as_str) {
        said.push(match cursor.contains('/') {
            true => format!("`cursor` {cursor}: send it as `since` for the next ones."),
            false => {
                format!("`cursor` {cursor}: send it as `since` to hear again what moved after it.")
            }
        });
    }
    let mut kept = Value::Object(kept);
    each::said_once(&mut kept, &["tasks", "docs", "pressing"]);
    Ok(told(spoken(&said), kept))
}

// The person may name a task other than the last: the open ones this client worked on here, beside it.
fn others_named(
    state: &State,
    left: &LeftOff,
    said: &mut Vec<String>,
    kept: &mut serde_json::Map<String, Value>,
) {
    let others: Vec<(&Task, jiff::Timestamp)> = left
        .open
        .iter()
        .filter(|(id, _)| Some(*id) != left.task)
        .filter_map(|(id, at)| state.tasks.get(id).map(|task| (task, *at)))
        .collect();
    if !others.is_empty() {
        let named: Vec<String> = others
            .iter()
            .map(|(task, at)| format!("{}, {}", named_task(state, task), when(*at)))
            .collect();
        said.push(format!(
            "{}: {}.",
            match (left.task, left.ended) {
                (Some(_), _) => "Other open task(s) an agent worked on here",
                (None, Some(_)) => "Open task(s) an agent here worked on before that one",
                (None, None) => "Open task(s) an agent worked on here",
            },
            named.join("; ")
        ));
        kept.insert(
            "others".into(),
            json!(
                others
                    .iter()
                    .map(|(task, at)| json!({
                        "id": task.id.to_string(),
                        "title": task.title,
                        "at": when(*at),
                    }))
                    .collect::<Vec<_>>()
            ),
        );
    }
    if left.task.is_some() || !others.is_empty() {
        said.push(NAMED_BY_TITLE.to_string());
    }
}

// A list of lines stands on lines of its own; the sentences around it run on.
fn spoken(said: &[String]) -> String {
    let mut all = String::new();
    for (at, one) in said.iter().enumerate() {
        let lined = |one: &String| one.starts_with("- ");
        if at > 0 {
            all.push(match lined(one) || lined(&said[at - 1]) {
                true => '\n',
                false => ' ',
            });
        }
        all.push_str(one);
    }
    all
}

const REPLAY: &str = "This was a replay: nothing was remembered, so your next call without `since` still tells what moved since your last call without it.";
const NAMED_BY_TITLE: &str = "If the person named a task, `workspace_read` it by its title.";
const TAGS_AT_A_GLANCE: usize = 40;
const AT_A_GLANCE: usize = 30;
