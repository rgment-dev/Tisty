use serde_json::{Value, json};
use tisty_core::State;

use super::git_label::{self, AS_OF, Read};
use crate::mcp::Refused;
use tisty_core::api::tasks::mother::{self, Unpublished};
use tisty_core::api::tasks::record_link;
use tisty_core::model::{Record, RecordKind, RecordStage, Task};

pub(super) const NAMED_AT_MOST: usize = 5;

pub(super) fn titled(one: &Record) -> String {
    format!("{:?}", one.title.chars().take(80).collect::<String>())
}

pub(super) fn named_records(
    task: &Task,
    records: Vec<&Record>,
    name: impl Fn(&Record, &str) -> String,
) -> String {
    let refs = crate::mcp::layer_refs::Refs::of(task);
    let mut named: Vec<String> = records
        .iter()
        .take(NAMED_AT_MOST)
        .map(|one| name(one, &refs.of_id(one.id)))
        .collect();
    if records.len() > NAMED_AT_MOST {
        named.push(format!("and {} more", records.len() - NAMED_AT_MOST));
    }
    named.join(", ")
}

pub(super) fn named_unpublished(task: &Task, git: &[(&Record, Read)]) -> String {
    let read = |one: &Record| {
        git.iter()
            .find(|(held, _)| held.id == one.id)
            .map(|(_, read)| format!("; git: {}", git_label::label(read)))
            .unwrap_or_default()
    };
    named_records(
        task,
        mother::unpublished(task).collect(),
        |one, at| match one.kind {
            RecordKind::Pr if one.is_branch() && one.branch.is_some() => {
                format!("{} with no PR ({at}{})", branch_named(one), read(one))
            }
            RecordKind::Pr if one.is_branch() => {
                format!("{} ({at}{})", branch_named(one), read(one))
            }
            RecordKind::Pr => format!(
                "PR {} ({}, {at}{})",
                titled(one),
                stage_word(one.stage),
                read(one)
            ),
            _ => format!("issue {} (open, {at})", titled(one)),
        },
    )
}

// A done with steps set aside is told so, never held: the person sees what was not done before confirming.
pub(super) fn discarded(task: &Task, kept: &mut Value) -> String {
    let set_aside: Vec<&tisty_core::model::Step> = task
        .steps
        .iter()
        .filter(|one| one.dropped.is_some())
        .collect();
    if set_aside.is_empty() {
        return String::new();
    }
    let refs = crate::mcp::layer_refs::Refs::of(task);
    let why = |one: &tisty_core::model::Step| {
        one.dropped
            .as_ref()
            .map(|it| it.why.clone())
            .unwrap_or_default()
    };
    kept["discarded"] = set_aside
        .iter()
        .map(|one| json!({ "ref": refs.of_id(one.id), "text": one.text, "why": why(one) }))
        .collect();
    let mut named: Vec<String> = set_aside
        .iter()
        .take(NAMED_AT_MOST)
        .map(|one| {
            format!(
                "{:?} ({}, why: {:?})",
                one.text.chars().take(80).collect::<String>(),
                refs.of_id(one.id),
                why(one).chars().take(120).collect::<String>()
            )
        })
        .collect();
    if set_aside.len() > NAMED_AT_MOST {
        named.push(format!("and {} more", set_aside.len() - NAMED_AT_MOST));
    }
    format!(
        " {} step(s) were discarded, not done: {}.",
        set_aside.len(),
        named.join(", ")
    )
}

pub(super) fn named_record(one: &Record, at: &str) -> String {
    format!("{} ({at})", branch_named(one))
}

/// A PR record as an agent acts on it: a branch by its own name, the title only beside it.
pub(super) fn branch_named(one: &Record) -> String {
    match (one.is_branch(), one.branch.as_deref()) {
        (true, Some(branch)) => format!("branch `{branch}`, {}", titled(one)),
        (true, None) => format!("PR record {} with no link or branch", titled(one)),
        (false, _) => format!("PR {}", titled(one)),
    }
}

pub(super) fn named_git(task: &Task, left: &[&(&Record, Read)]) -> String {
    let refs = crate::mcp::layer_refs::Refs::of(task);
    left.iter()
        .map(|(one, read)| {
            format!(
                "{} ({}): {}",
                branch_named(one),
                refs.of_id(one.id),
                git_label::label(read)
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

// Git only suggests: one warning, and the agent who knows better says why and is heard.
pub(super) fn not_yet(task: &Task, left: &[&(&Record, Read)]) -> Refused {
    Refused::Tool(format!(
        "{:?} is not said done yet: {AS_OF}, {}. Nothing was said. If it stays unpublished on \
         purpose, say done again now with `why`, such as \"not part of this task\" or \"closed \
         hours: published when the window opens\"; the person reads it beside your proof. If it \
         should be published first, commit what is left, publish it the way this person works \
         (pushing may be theirs), and say done again.",
        task.title,
        named_git(task, left)
    ))
}

fn stage_word(stage: RecordStage) -> String {
    serde_json::to_value(stage)
        .ok()
        .and_then(|said| said.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// Said beside the counts a finished task leaves, in the same words and keys.
pub(in crate::mcp) fn left_open(left: Unpublished) -> Value {
    let mut kept = json!({ "prs": left.prs, "issues": left.issues });
    if left.branches > 0 {
        kept["branches"] = json!(left.branches);
    }
    kept
}

pub(in crate::mcp) fn not_published(left: Unpublished) -> String {
    [
        (left.branches, "branch(es) with no PR"),
        (left.prs, "open PR(s)"),
        (left.issues, "open issue(s)"),
    ]
    .into_iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, word)| format!("{n} {word}"))
    .collect::<Vec<_>>()
    .join(", ")
}

// `pr` and `branch` only name where the work landed: the PR list is the records of the task, its mother and its parts.
pub(super) fn unrecorded(
    state: &State,
    task: &tisty_core::model::Task,
    pr: Option<&str>,
    branch: Option<&str>,
) -> String {
    let Some(pr) = pr.map(str::trim).filter(|one| !one.is_empty()) else {
        return branch_unrecorded(state, task, branch);
    };
    let asked = record_link::read(pr);
    let repo = asked.as_ref().and_then(|link| link.repo.clone());
    let (named_repo, after_hash) = match pr.rsplit_once('#') {
        Some((repo, number)) if !repo.is_empty() && !repo.contains("://") => (Some(repo), number),
        _ => (None, pr.trim_start_matches('#')),
    };
    let repo = repo.or_else(|| {
        named_repo.and_then(|named| {
            record_link::read(&format!("https://github.com/{named}/pull/0"))
                .and_then(|link| link.repo)
        })
    });
    let number = after_hash
        .parse::<u64>()
        .ok()
        .or_else(|| asked.and_then(|link| link.number));
    let mother = task.part_of.and_then(|whole| state.tasks.get(&whole));
    let held = std::iter::once(task)
        .chain(mother)
        .chain(state.parts_of(task.id))
        .flat_map(|one| one.records.iter())
        .filter(|one| one.kind == tisty_core::model::RecordKind::Pr)
        .filter_map(|one| one.url.as_deref())
        .filter_map(record_link::read)
        .any(|link| {
            number.is_some()
                && link.number == number
                && repo
                    .as_ref()
                    .is_none_or(|asked| link.repo.as_ref() == Some(asked))
        });
    match held {
        true => String::new(),
        false => format!(
            " {pr} is not among its records: `task_note` with `record` (`kind: \"pr\"`, its \
             `url` and stage) puts it in the task's pull requests."
        ),
    }
}

// A branch a done names and no record holds is said here, by the server, the one that advises after a done.
fn branch_unrecorded(state: &State, task: &Task, branch: Option<&str>) -> String {
    let Some(branch) = branch.map(str::trim).filter(|one| !one.is_empty()) else {
        return String::new();
    };
    let mother = task.part_of.and_then(|whole| state.tasks.get(&whole));
    let held = std::iter::once(task)
        .chain(mother)
        .chain(state.parts_of(task.id))
        .flat_map(|one| one.records.iter())
        .any(|one| one.kind == RecordKind::Pr && one.branch.as_deref() == Some(branch));
    match held {
        true => String::new(),
        false => format!(
            " Branch `{branch}` is not among its records: `task_note` with `record` (`kind: \
             \"pr\"`, `stage: \"open\"`, `branch`, `repo`) puts it there."
        ),
    }
}
