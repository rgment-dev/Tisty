use serde_json::{Value, json};
use tisty_core::api::documents::docs;
use tisty_core::api::tasks::view;
use tisty_core::model::{Task, TaskId};

use super::super::super::super::layer_refs;
use super::super::super::super::unpathing::{PATH_MARK, fenced_in};
use super::super::super::looking::kept_here;
use super::super::ranking::{self, newest_said};

const LINE_FOUND_AT_MOST: usize = 120;

pub(super) const REACH: &str = "A line found in a note names it by its `note` id, and a step's line or a \
     note on a step names that step's `ref`: `workspace_read` with the task and that `ref` (or the \
     `note` id as the `ref`) opens just it, instead of its index and every step.";

/// Where a task's line was found: the note it sits in and the step, so one read reaches it.
pub(super) struct Where {
    kind: &'static str,
    pub(super) line: String,
    note: Option<String>,
    step: Option<String>,
}

impl Where {
    fn at(kind: &'static str) -> Self {
        Self {
            kind,
            line: String::new(),
            note: None,
            step: None,
        }
    }

    // A `ref` opens a note or a step only on a task kept in layers; read whole, it holds them all,
    // so neither is named there.
    fn of(task: &Task, said: &ranking::Said) -> Self {
        let layered = task.read_in_layers();
        let refs = layer_refs::Refs::of(task);
        Self {
            kind: said.kind,
            line: String::new(),
            note: said.note.filter(|_| layered).map(|id| id.to_string()),
            step: said
                .step
                .filter(|_| layered)
                .map(|id| refs.of_id(id))
                .filter(|one| !one.is_empty()),
        }
    }

    pub(super) fn reaches(&self) -> bool {
        self.note.is_some() || self.step.is_some()
    }

    pub(super) fn label(&self) -> String {
        let mut said = self.kind.to_string();
        let mut at: Vec<String> = Vec::new();
        if let Some(note) = &self.note {
            at.push(format!("note {note}"));
        }
        if let Some(step) = &self.step {
            at.push(format!("`ref` {step}"));
        }
        if !at.is_empty() {
            said.push_str(&format!(" ({})", at.join(", ")));
        }
        said
    }

    pub(super) fn put(&self, one: &mut Value) {
        one["in"] = json!(self.kind);
        one["line"] = json!(self.line);
        if let Some(note) = &self.note {
            one["note"] = json!(note);
        }
        if let Some(step) = &self.step {
            one["ref"] = json!(step);
        }
    }
}

pub(super) fn wheres_of(
    hits: &[&Task],
    lined: &std::collections::HashMap<TaskId, String>,
    terms: &[String],
    with_lines: bool,
    hid: &mut bool,
) -> Vec<Option<Where>> {
    hits.iter()
        .map(|task| {
            if !with_lines {
                return None;
            }
            let (whereabouts, (shown, unpathed)) = match lined.get(&task.id) {
                Some(line) => (Where::at("document"), quoted(line, kept_here(line), terms)),
                None => {
                    let said = newest_said(task, terms)?;
                    let kept = kept_where(task, said.kind, &said.line);
                    let by = view::unnamed(task, terms);
                    (Where::of(task, &said), quoted(&said.line, kept, &by))
                }
            };
            *hid |= unpathed;
            Some(Where {
                line: shown,
                ..whereabouts
            })
        })
        .collect()
}

/// A line `brain` quotes is read as it sits where it came from: inside a fence it is an example.
fn kept_where(task: &Task, kind: &str, line: &str) -> String {
    let fenced = match kind {
        "journal" => task.journal().any(|one| fenced_in(&one.body, line)),
        "description" => task
            .description
            .as_deref()
            .is_some_and(|body| fenced_in(body, line)),
        _ => false,
    };
    if fenced {
        line.to_string()
    } else {
        kept_here(line)
    }
}

// Paths go before the cut, so none is left half shown; a word that was only in one is sought at its mark.
pub(super) fn quoted(line: &str, kept: String, by: &[String]) -> (String, bool) {
    let unpathed = kept != line;
    let lost = unpathed && {
        let flat = tisty_core::text::folded(&kept);
        !by.iter().any(|term| flat.contains(term.as_str()))
    };
    let shown = match lost {
        true => docs::cut_around(kept, &[PATH_MARK.to_string()], LINE_FOUND_AT_MOST),
        false => docs::cut_around(kept, by, LINE_FOUND_AT_MOST),
    };
    let marked = unpathed && shown.contains(PATH_MARK);
    (shown, marked)
}
