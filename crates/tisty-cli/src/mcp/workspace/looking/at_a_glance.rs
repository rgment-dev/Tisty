use serde_json::{Value, json};
use tisty_core::{Paths, State};

use super::super::reviewing;
use crate::mcp::documents::{diary, ideas};

pub(super) fn at_hand(
    paths: &Paths,
    state: &State,
    today: jiff::civil::Date,
) -> impl Iterator<Item = (&'static str, String, Value)> {
    [
        ("ideas", ideas::glance(paths, state)),
        ("diary", diary::glance(paths, state)),
        ("review", reviewing::glance(paths, state, today)),
    ]
    .into_iter()
    .filter_map(|(key, glanced)| glanced.map(|(told, sheet)| (key, told, sheet)))
}

pub(super) fn said_done_waiting(
    state: &State,
    kept: &mut serde_json::Map<String, Value>,
) -> Option<String> {
    let waiting = state
        .tasks
        .values()
        .filter(|one| one.is_open() && !one.folded() && one.resolved.is_some())
        .count();
    (waiting > 0).then(|| {
        kept.insert("said_done_waiting".into(), json!(waiting));
        format!(
            "{waiting} task(s) said done or not doing wait for the person: `workspace_search` \
             with `said_done: true` lists them."
        )
    })
}

pub(super) fn open_by_list(listed: &[(&str, usize)], (named, inbox): (&str, usize)) -> String {
    let all: String = listed
        .iter()
        .map(|(name, open)| format!("{name} {open}, "))
        .collect();
    format!(
        "Open by list: {all}and {inbox} in no list, which `workspace_search` with `list` «{named}» brings."
    )
}

pub(in crate::mcp) fn counted_tags(state: &State) -> Vec<(&str, usize)> {
    let mut how: std::collections::BTreeMap<&str, usize> = Default::default();
    for one in state
        .tasks
        .values()
        .filter(|task| !task.hidden && task.twin_of.is_none())
        .flat_map(|task| &task.tags)
        .chain(state.papers().flat_map(|one| &one.tags))
    {
        *how.entry(one.as_str()).or_default() += 1;
    }
    let mut tags: Vec<(&str, usize)> = how.into_iter().collect();
    tags.sort_by(|(one, mine), (other, theirs)| theirs.cmp(mine).then(one.cmp(other)));
    tags
}

pub(super) fn newest_told(newest: &[Value]) -> String {
    let named: Vec<String> = newest
        .iter()
        .map(|one| {
            format!(
                "{:?} [{}]",
                one["title"].as_str().unwrap_or_default(),
                one["doc"].as_str().unwrap_or_default()
            )
        })
        .collect();
    format!("Newest documents: {}.", named.join(", "))
}

pub(super) fn newest_docs(state: &State) -> Vec<Value> {
    let mut newest: Vec<&tisty_core::model::Kept> =
        state.papers().filter(|one| !state.held_away(one)).collect();
    newest.sort_by_key(|one| std::cmp::Reverse((one.wrote, one.id)));
    newest
        .iter()
        .take(NEWEST_AT_CATCH_UP)
        .map(|one| json!({ "doc": one.file, "title": one.title }))
        .collect()
}

const NEWEST_AT_CATCH_UP: usize = 3;
