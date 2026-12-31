use serde_json::{Value, json};
use tisty_core::model::LogEntry;

use super::{Reading, Told, keys};
use crate::mcp::kept::layer_refs;
use crate::mcp::kept::layer_refs::{Held, Refs};
use crate::mcp::kept::naming_tasks::{UNPATHED, kept_here};
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::shown::when;
use crate::mcp::tasks::note_files;
use crate::mcp::tasks::task_reading::{Asked, Label, Window, window};

impl Reading<'_> {
    pub(super) fn notes_on(&self, step: Option<tisty_core::model::StepId>) -> Vec<&LogEntry> {
        self.task
            .journal()
            .filter(|one| self.on_a_step(one.step) == step)
            .collect()
    }

    /// `steps` names the step each note is on, where notes of several steps read together.
    pub(super) fn notes_window<'n>(
        &self,
        notes: &[&'n LogEntry],
        widened: Option<Asked>,
        after: Option<jiff::Timestamp>,
        steps: bool,
    ) -> Window<'n> {
        let refs = Refs::of(self.task);
        window(notes, widened, after, kept_here, |one| Label {
            by: one
                .by
                .as_ref()
                .and_then(|by| self.who(by, one.via.as_deref(), one.at)),
            step: self
                .on_a_step(one.step)
                .filter(|_| steps)
                .map(|step| refs.of_id(step)),
            key: self.task.important(one.id).is_some(),
        })
    }

    pub(super) fn important(&self, refs: &Refs) -> Vec<(String, Value)> {
        let mut marks: Vec<_> = self.task.marks.iter().collect();
        marks.sort_by_key(|(_, marked)| std::cmp::Reverse(marked.at));
        marks
            .into_iter()
            .filter_map(|(target, marked)| {
                let by = self.who(&marked.by, marked.via.as_deref(), marked.at);
                if let Some(note) = layer_refs::note(self.task, &target.to_string()) {
                    let (said, kept) = keys::key_note(self.task, note, marked, by);
                    return Some((format!("\n- {said}"), kept));
                }
                let named = match refs.find(self.task, &refs.of_id(*target))? {
                    Held::Step(one) => one.text.clone(),
                    Held::Record(one) => one.title.clone(),
                    Held::Note(_) => return None,
                };
                let mut kept =
                    json!({ "ref": refs.of_id(*target), "text": named, "at": when(marked.at) });
                if let Some(by) = &by {
                    kept["by"] = json!(by);
                }
                let told = format!(
                    "\n- {} {named} ({}{})",
                    refs.of_id(*target),
                    when(marked.at),
                    by.map(|by| format!(", by {by}")).unwrap_or_default()
                );
                Some((told, kept))
            })
            .collect()
    }

    /// One journal note, whole, however long it is: the index cuts notes, and this is the way
    /// back to one without bringing every later note along.
    pub(super) fn note_read(
        &self,
        refs: &Refs,
        note: &LogEntry,
        args: &Value,
    ) -> Result<Told, Refused> {
        let body = kept_here(&note.body);
        let mut told = Told::new();
        let mut kept = json!({
            "note": note.id.to_string(),
            "at": when(note.at),
            "body": body,
        });
        let mut about = vec![when(note.at)];
        if let Some(by) = note
            .by
            .as_ref()
            .and_then(|by| self.who(by, note.via.as_deref(), note.at))
        {
            about.push(format!("by {by}"));
            kept["by"] = json!(by);
        }
        if let Some(step) = self.on_a_step(note.step) {
            about.push(format!("on step {}", refs.of_id(step)));
            kept["step"] = json!(refs.of_id(step));
        }
        if let Some(old) = note.replaces {
            about.push(format!("replaces note {old}"));
            kept["replaces"] = json!(old.to_string());
        }
        if self.task.replaced().contains(&note.id) {
            about.push("replaced since".into());
            kept["replaced"] = json!(true);
        }
        told.text.push_str(&format!(
            "note {} ({}):\n{}",
            note.id,
            about.join(", "),
            body
        ));
        if body != note.body {
            told.text.push_str(&format!("\n\n{UNPATHED}"));
            kept["unpathed"] = json!(UNPATHED);
        }
        if let Some(read) = note_files::of_note(self.paths, &note.body, args)? {
            told.text.push_str(&read.text);
            kept["files"] = read.files;
            if let Some(next) = read.next {
                kept["next"] = json!(next);
            }
        }
        if let Value::Object(kept) = kept {
            told.whole = kept;
        }
        Ok(told)
    }
}
