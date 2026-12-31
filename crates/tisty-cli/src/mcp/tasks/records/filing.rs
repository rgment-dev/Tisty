use serde_json::{Value, json};
use tisty_core::api::tasks::link_kind::mistaken;
use tisty_core::api::tasks::record_link::{branch_record_id, record_id};
use tisty_core::event::{Op, RecordAdd};
use tisty_core::model::{RecordKind, RecordStage, StepId, Task};
use tisty_core::{Pen, State, Store};
use ulid::Ulid;

use super::asking::{Asked, fits, not_its_kind};
use super::wording::{kind_said, stage_word};
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::layer_refs::{Refs, kind_word};
use crate::mcp::kept::refused::{Refused, moved};
use crate::mcp::kept::telling::told;
use crate::mcp::kept::within_reach::still_in_sight;

pub(super) const TITLE_AT_MOST: usize = 200;

// A first line this short reads as a status, not a name, so the answer says how to give one.
const TITLE_WORDS_AT_LEAST: usize = 3;
// A check that failed and was fixed at once is still told: the window shows the pull request's road.
const PR_MOVES_ON: &str = ": `failed`, with what failed, as soon as a check or review fails, even \
                           one you fix at once; `fixed` with the new `commit`; `merged` once you \
                           see it merged.";

pub(super) fn fresh(
    mut store: Store,
    task: &Task,
    asked: &Asked,
    step: Option<StepId>,
    body: &str,
    note: Op,
) -> Result<Value, Refused> {
    let Some(kind) = asked.kind else {
        return Err(Refused::Tool(
            "A new record needs `kind`: `pr`, `issue` or `pending`.".into(),
        ));
    };
    fits(kind, asked)?;
    let id = task.id;
    if let Some(url) = &asked.url
        && kind != RecordKind::Pending
        && let Some(seen) = mistaken(kind_word(kind), url)
    {
        return Err(not_its_kind(task, step, kind, url, seen));
    }
    let record = match (&asked.url, asked.repo(), &asked.branch) {
        (Some(url), _, _) => record_id(id, url),
        (None, Some(repo), Some(branch))
            if task.record(branch_record_id(id, &repo, branch)).is_none() =>
        {
            branch_record_id(id, &repo, branch)
        }
        _ => Ulid::generate(),
    };
    let (title, why, cut) = match &asked.title {
        Some(named) => (named.clone(), Some(body.trim().to_string()), false),
        None => titled(body),
    };
    let mut add = RecordAdd::new(record, kind, title.clone(), asked.stage);
    add.step = step;
    add.url = asked.url.clone();
    add.why = why;
    add.repo = asked.repo();
    add.branch = asked.branch.clone();
    add.commit = asked.commit.clone();
    let repo = add.repo.clone();
    let ops = vec![Op::TaskRecord { id, d: add }, note];
    let written = store
        .write_unless(ops, |events| {
            State::replay(events)
                .tasks
                .get(&id)
                .is_none_or(|now| !still_in_sight(now) || now.record(record).is_some())
        })
        .map_err(hitch)?;
    if written.is_none() {
        return Err(moved(task));
    }
    let named = Refs::with(task, Some((record, kind))).of_id(record);
    let branch = kind == RecordKind::Pr && asked.url.is_none();
    let what = match (branch, &asked.branch) {
        (true, Some(name)) => format!("branch `{name}`, {title:?},"),
        (true, None) => format!("branch {title:?}"),
        (false, _) => format!("{} {title:?}", kind_said(kind)),
    };
    let on = step
        .and_then(|one| task.step(one))
        .map(|one| format!(", on its step {:?}", one.text))
        .unwrap_or_default();
    let mut cut_said = match (cut, &asked.title) {
        (true, _) => format!(
            " Its first line ran past {TITLE_AT_MOST} characters, so the title is cut there; \
             `title` names it."
        ),
        (false, None) if title.split_whitespace().count() < TITLE_WORDS_AT_LEAST => {
            " Its title is the body's first line; `title` names it.".to_string()
        }
        (false, _) => String::new(),
    };
    if kind == RecordKind::Pr && asked.stage.open() {
        let nothing_to_read = asked.url.is_none()
            && asked.repo().is_none()
            && asked.branch.is_none()
            && asked.commit.is_none();
        let wanted: Vec<&str> = [
            (nothing_to_read, "`repo` (`host/owner/name`)"),
            (
                asked.commit.is_none(),
                "`commit` (the full hash of the last commit on its branch)",
            ),
        ]
        .into_iter()
        .filter_map(|(wanted, name)| wanted.then_some(name))
        .collect();
        if !wanted.is_empty() {
            cut_said.push_str(&format!(
                " Send its {} with this record's `ref` once you have them: Tisty reads git on \
                 this computer by them.",
                wanted.join(" and ")
            ));
        }
    }
    if step.is_none() && kind != RecordKind::Pending && task.steps.iter().any(|one| one.open()) {
        cut_said.push_str(
            " It sits on no step, so it never comes up in what is up next: a record of one step \
             is filed with `step`.",
        );
    }
    let (no_pr, send) = match branch {
        true => (
            ", with no pull request yet",
            "Send this `ref` again with `task_note` (`record`) and its `url` when the pull request \
             opens, and as it moves on",
        ),
        false => (
            "",
            "Send its `url` or this `ref` again with `task_note` (`record`) as it moves on",
        ),
    };
    let mut said = json!({
        "id": id.to_string(),
        "title": task.title,
        "record": named,
        "kind": kind,
        "stage": asked.stage,
        "url": asked.url,
        "repo": repo,
    });
    if branch {
        said["published"] = json!("branch");
    }
    Ok(told(
        format!(
            "Filed the {what} on {:?}{on} as {named}, {}{no_pr}.{cut_said} {send}{}",
            task.title,
            stage_word(asked.stage),
            match (kind, asked.stage) {
                (RecordKind::Pr, RecordStage::Open | RecordStage::Failed | RecordStage::Fixed) => {
                    PR_MOVES_ON
                }
                _ => ".",
            }
        ),
        said,
    ))
}

pub(super) fn note_body(note: &Op) -> String {
    match note {
        Op::TaskLog { d, .. } => d.body.clone(),
        _ => String::new(),
    }
}

// The first line names the record; it never changes after, so a later «Merged.» is only its why.
fn titled(body: &str) -> (String, Option<String>, bool) {
    let mut lines = body.lines().map(str::trim).skip_while(|one| one.is_empty());
    let first = lines.next().unwrap_or_default();
    let heading = first.trim_start_matches('#');
    let first = match heading.starts_with(' ') {
        true => heading.trim(),
        false => first,
    };
    let cut = first.chars().count() > TITLE_AT_MOST;
    let title: String = match cut {
        true => format!(
            "{}…",
            first.chars().take(TITLE_AT_MOST - 1).collect::<String>()
        ),
        false => first.to_string(),
    };
    let rest = lines.collect::<Vec<_>>().join("\n").trim().to_string();
    (title, (!rest.is_empty()).then_some(rest), cut)
}
