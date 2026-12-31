use tisty_core::State;
use tisty_core::model::Task;

pub(in crate::mcp) use super::super::kept::dropped_tasks::{
    ONLY_THIS, card, decided_not_to_do, reason, refused, told,
};

pub(in crate::mcp) const SHOWN_AT_MOST: usize = 3;

/// Matched on what the agent may see of it, title and reason, so its other words stay unread.
pub(in crate::mcp) fn matching<'a>(state: &'a State, query: &str) -> Vec<&'a Task> {
    let wanted = tisty_core::text::telling(query);
    if wanted.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(usize, &Task)> = state
        .tasks
        .values()
        .filter(|task| decided_not_to_do(task) && task.twin_of.is_none())
        .filter_map(|task| {
            let said = format!("{} {}", task.title, reason(state, task).unwrap_or_default());
            let words = tisty_core::text::telling(&said);
            let met = wanted
                .iter()
                .filter(|one| words.iter().any(|word| word.starts_with(one.as_str())))
                .count();
            (met > 0 && met * 2 >= wanted.len()).then_some((met, task))
        })
        .collect();
    found.sort_by_key(|(met, task)| {
        (
            std::cmp::Reverse(*met),
            std::cmp::Reverse(task.completed_at),
        )
    });
    found.into_iter().map(|(_, task)| task).collect()
}

/// The newest dropped task whose title says what this one does, so the same work is not filed again.
pub(in crate::mcp) fn alike<'a>(state: &'a State, title: &str) -> Option<&'a Task> {
    let wanted = tisty_core::text::subject(title);
    if wanted.is_empty() {
        return None;
    }
    state
        .tasks
        .values()
        .filter(|task| decided_not_to_do(task) && task.twin_of.is_none())
        .filter(|task| same_work(&wanted, &tisty_core::text::subject(&task.title)))
        .max_by_key(|task| task.completed_at)
}

// Holding back a proposal costs the agent a call, so it takes most words in common, not a shared prefix like «Tisty MCP:».
fn same_work(one: &str, other: &str) -> bool {
    if one == other {
        return true;
    }
    let words = |subject: &str| -> std::collections::BTreeSet<String> {
        tisty_core::text::telling(subject).into_iter().collect()
    };
    let (a, b) = (words(one), words(other));
    let shared = a.intersection(&b).count();
    let either = a.union(&b).count();
    shared >= 2 && shared * 4 >= either * 3
}

#[cfg(test)]
#[path = "dropped_test.rs"]
mod tests;
