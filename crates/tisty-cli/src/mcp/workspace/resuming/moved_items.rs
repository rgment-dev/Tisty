use std::collections::BTreeSet;

use serde_json::{Value, json};
use tisty_core::api::mcp::agent;
use tisty_core::api::tasks::mother;
use tisty_core::api::tasks::task_docs;
use tisty_core::event::Event;
use tisty_core::{DeviceId, Op, State};

use super::super::looking::brief;
use super::item_moved::{Moving, Went, handed_on, moving, steps_landed};
use super::seen_mark::{Heard, Seen, bump, seen_whole};
use super::window::Since;
use crate::mcp::kept::hands::{signed_by_another, whose};
use crate::mcp::kept::shown::when;
use crate::mcp::tasks::saying;

pub(in crate::mcp) const MOVED_SHOWN: usize = 5;

/// Asked with `since`, a page lists this many of what moved, tasks and documents together.
pub(in crate::mcp) const MOVED_PAGE: usize = 25;

pub(in crate::mcp) struct Asked<'a> {
    pub(in crate::mcp) since: &'a Since,
    pub(in crate::mcp) mine_too: bool,
    pub(in crate::mcp) seen: Seen,
    pub(in crate::mcp) heard: Heard,
}

pub(in crate::mcp) struct Moved {
    pub(in crate::mcp) tasks: Vec<Value>,
    pub(in crate::mcp) tasks_all: usize,
    pub(in crate::mcp) docs: Vec<Value>,
    pub(in crate::mcp) docs_all: usize,
    /// Who else moved what is shown; this client is named on each line, never here.
    pub(in crate::mcp) by: BTreeSet<String>,
    pub(in crate::mcp) seen: Seen,
    /// What the next look without `since` skips: the items listed while a page was cut.
    pub(in crate::mcp) heard: Heard,
    /// One line for each shown, tasks and documents in the order they first moved.
    pub(in crate::mcp) lines: Vec<String>,
    /// Asked with `since`: how many were heard before this page, and how many come after it.
    pub(in crate::mcp) skipped: usize,
    pub(in crate::mcp) page: usize,
    pub(in crate::mcp) after: usize,
    pub(in crate::mcp) tasks_more: usize,
    pub(in crate::mcp) docs_more: usize,
}

impl Moved {
    pub(in crate::mcp) fn cut(&self) -> bool {
        self.skipped + self.page < self.tasks_all + self.docs_all
    }
}

pub(in crate::mcp) fn moved_since(
    state: &State,
    log: &[Event],
    asked: Asked,
    me: &DeviceId,
    today: jiff::civil::Date,
) -> Moved {
    let owners = task_docs::behind(state);
    let touched = |one: &Event| -> Option<(Moving, Option<String>, String)> {
        if !asked.since.passed(one) {
            return None;
        }
        let (other, hand) = hand_named(state, one, me);
        if !asked.mine_too && other.is_none() {
            return None;
        }
        moving(state, &owners, one)
            .filter(|item| !already_heard(&asked.heard, *item, one))
            .map(|item| (item, other, hand))
    };
    let touches: Vec<Option<(Moving, Option<String>, String)>> = log.iter().map(touched).collect();
    // Every item in the order it first moved, with where in the log that was.
    let mut order: Vec<(Moving, usize)> = Vec::new();
    let mut known: BTreeSet<Moving> = BTreeSet::new();
    for (at, one) in touches.iter().enumerate() {
        if let Some((item, _, _)) = one
            && known.insert(*item)
        {
            order.push((*item, at));
        }
    }
    let (tasks_all, docs_all) = (
        order.iter().filter(|(one, _)| one.is_task()).count(),
        order.len() - order.iter().filter(|(one, _)| one.is_task()).count(),
    );
    // Asked with `since`, a page is a run of items; without it, the seen-mark stops before the first left out.
    let (skipped, page, heard_up_to) = match asked.since {
        Since::Asked(window) => {
            let skipped = window.skip.min(order.len());
            let page = &order[skipped..(skipped + MOVED_PAGE).min(order.len())];
            (skipped, page, log.len())
        }
        _ => {
            let mut kinds = [0usize; 2];
            let shown = order
                .iter()
                .position(|(item, _)| {
                    let kind = &mut kinds[usize::from(item.is_task())];
                    *kind += 1;
                    *kind > MOVED_SHOWN
                })
                .unwrap_or(order.len());
            let up_to = order.get(shown).map_or(log.len(), |(_, at)| *at);
            (0, &order[..shown], up_to)
        }
    };
    let mut went: Vec<Went> = page
        .iter()
        .map(|(item, at)| Went::new(*item, log[*at].timestamp))
        .collect();
    let landed = steps_landed(log);
    let mut referred = BTreeSet::new();
    for (one, touch) in log.iter().zip(touches) {
        // One asked for again is written twice at once: what changed, and the whole of it.
        if let (Op::TaskRef { id, d }, Some(tx)) = (&one.op, one.batch)
            && !referred.insert((tx, *id, d.reference))
        {
            continue;
        }
        if let Some((item, other, hand)) = touch
            && let Some(at) = went.iter_mut().find(|was| was.item == item)
        {
            at.heard(one, handed_on(&landed, one), other, hand);
        }
    }
    let mut seen = asked.seen;
    for one in &log[..heard_up_to] {
        bump(&mut seen, one);
    }
    let read_whole = seen_whole(log);
    let mut heard: Heard = asked
        .heard
        .into_iter()
        .filter(|(_, up_to)| !covered(&seen, up_to))
        .collect();
    if heard_up_to < log.len() {
        for (item, _) in page {
            heard.insert(item.key(), read_whole.clone());
        }
    }
    let left = &order[skipped + page.len()..];
    let after = left.len();
    let tasks_more = left.iter().filter(|(one, _)| one.is_task()).count();
    let mut by = BTreeSet::new();
    let mut tasks = Vec::new();
    let mut docs = Vec::new();
    let mut lines = Vec::new();
    for one in went {
        let told = match one.item {
            Moving::Task(id) => state.tasks.get(&id).map(|task| brief(task, state, today)),
            Moving::Paper(id) => state
                .docs
                .get(&id)
                .map(|kept| json!({ "doc": kept.file, "title": kept.title })),
        };
        let Some(mut told) = told else {
            continue;
        };
        let mut moved = one.said();
        let left = match one.item {
            Moving::Task(id) => state
                .tasks
                .get(&id)
                .map(mother::Unpublished::said_done)
                .unwrap_or_default(),
            Moving::Paper(_) => Default::default(),
        };
        if left.any() {
            moved.push_str(&format!(
                "; said done, not published: {}",
                saying::not_published(left)
            ));
            told["not_published"] = saying::left_open(left);
        }
        let at = when(one.last);
        let hands: Vec<&String> = one.hands.iter().collect();
        lines.push(line(&told, &moved, &at, &hands));
        told["moved"] = json!(moved);
        told["at"] = json!(at);
        if !one.hands.is_empty() {
            told["by"] = json!(one.hands);
        }
        by.extend(one.others);
        match one.item.is_task() {
            true => tasks.push(told),
            false => docs.push(told),
        }
    }
    Moved {
        tasks,
        tasks_all,
        docs,
        docs_all,
        by,
        seen,
        heard,
        lines,
        skipped,
        page: page.len(),
        after,
        tasks_more,
        docs_more: after - tasks_more,
    }
}

// Each line names the client, this session's too: a host that keeps only the text still sees who.
fn hand_named(state: &State, event: &Event, me: &DeviceId) -> (Option<String>, String) {
    let other = mover(state, event, me);
    let named = other.clone().unwrap_or_else(|| {
        event
            .via
            .as_deref()
            .map_or_else(|| "an assistant".to_string(), agent::client_named)
    });
    (other, named)
}

fn mover(state: &State, event: &Event, me: &DeviceId) -> Option<String> {
    let signed = match &event.op {
        Op::DocSaid { d, .. } => d.by.as_deref(),
        _ => None,
    };
    signed_by_another(state, &event.device, signed).or_else(|| {
        whose(
            state,
            &event.device,
            event.via.as_deref(),
            event.timestamp,
            me,
        )
    })
}

fn already_heard(heard: &Heard, item: Moving, event: &Event) -> bool {
    heard
        .get(&item.key())
        .and_then(|seen| seen.get(&event.device.0))
        .is_some_and(|up_to| (event.timestamp, event.seq) <= *up_to)
}

fn covered(by: &Seen, heard: &Seen) -> bool {
    heard
        .iter()
        .all(|(device, up_to)| by.get(device).is_some_and(|mark| mark >= up_to))
}

// The same row the JSON carries, so a client that hands on only the text sees what it sees.
fn line(told: &Value, moved: &str, at: &str, hands: &[&String]) -> String {
    let title = told["title"].as_str().unwrap_or_default();
    let named = match told.get("doc").and_then(Value::as_str) {
        Some(file) => format!("doc {title:?} [{file}]"),
        None => {
            let id = told["id"].as_str().unwrap_or_default();
            let place = told
                .get("list")
                .and_then(Value::as_str)
                .map_or_else(|| "in the inbox".to_string(), |list| format!("in {list}"));
            format!("task {title:?} [{id}] {place}")
        }
    };
    let by = match hands.is_empty() {
        true => String::new(),
        false => format!(
            "; by {}",
            hands
                .iter()
                .map(|one| one.as_str())
                .collect::<Vec<_>>()
                .join(" and ")
        ),
    };
    format!("- {named} — {moved}; last moved {at}{by}")
}
