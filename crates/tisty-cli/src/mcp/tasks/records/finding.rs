use serde_json::{Value, json};
use tisty_core::api::tasks::record_link::record_id;
use tisty_core::model::{Record, RecordKind, Task};

use super::asking::Asked;
use crate::mcp::kept::layer_refs::{Held, Refs};
use crate::mcp::kept::refused::Refused;

pub(super) fn held_record<'a>(
    task: &'a Task,
    refs: &Refs,
    asked: &Asked,
) -> Result<Option<&'a Record>, Refused> {
    if let Some(said) = &asked.by_ref {
        return match refs.find(task, said) {
            Some(Held::Record(one)) => Ok(Some(one)),
            Some(Held::Step(_)) => Err(Refused::Tool(format!(
                "{said:?} is a step: `ref` in `record` names a record, and a note about a step \
                 names it in `step`. Nothing was written."
            ))),
            Some(Held::Note(_)) | None => Err(Refused::Tool(format!(
                "{said:?} is not a record of {:?}: leave `ref` out and send `kind` to file a new \
                 one. Nothing was written.",
                task.title
            ))),
        };
    }
    Ok(by_link(task, asked).or_else(|| on_its_branch(task, asked)))
}

pub(super) fn by_link<'a>(task: &'a Task, asked: &Asked) -> Option<&'a Record> {
    asked.url.as_deref().and_then(|url| {
        task.record(record_id(task.id, url)).or_else(|| {
            task.records
                .iter()
                .find(|one| one.url.as_deref().is_some_and(|had| same_link(had, url)))
        })
    })
}

// The answer opens with how the record was met, so a move is never read as a new record.
pub(super) fn met_by_branch(
    mut answer: Value,
    refs: &Refs,
    record: &Record,
    title: Option<&str>,
) -> Value {
    let named = refs.of_id(record.id);
    let mut line = format!(
        "Same branch `{}` as {named}, so this moved that record rather than filing another.",
        record.branch.as_deref().unwrap_or_default()
    );
    if let Some(title) = title {
        line.push_str(&format!(
            " Its title stays {:?}, not {title:?}: send its `ref` with `title` to rename it.",
            record.title
        ));
    }
    if let Some(text) = answer["content"][0]["text"].as_str() {
        answer["content"][0]["text"] = json!(format!("{line} {text}"));
    }
    if let Some(said) = answer["structuredContent"]["said"].as_str() {
        answer["structuredContent"]["said"] = json!(format!("{line} {said}"));
    }
    if answer["structuredContent"].is_object() {
        answer["structuredContent"]["met_by"] = json!("branch");
    }
    answer
}

// A branch noted before its pull request opened is the same record once the link comes.
fn on_its_branch<'a>(task: &'a Task, asked: &Asked) -> Option<&'a Record> {
    let branch = asked.branch.as_deref()?;
    let repo = asked.repo();
    task.records.iter().find(|one| {
        one.kind == RecordKind::Pr
            && one.stage.open()
            && one.branch.as_deref() == Some(branch)
            && (one.url.is_none() || asked.url.is_none())
            && match (&one.repo, &repo) {
                (Some(had), Some(said)) => had == said,
                _ => true,
            }
    })
}

pub(super) fn same_link(had: &str, said: &str) -> bool {
    had.trim()
        .trim_end_matches('/')
        .eq_ignore_ascii_case(said.trim().trim_end_matches('/'))
}
