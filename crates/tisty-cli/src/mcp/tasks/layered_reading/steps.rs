use serde_json::{Map, Value, json};
use tisty_core::api::documents::{attach, docs};
use tisty_core::api::tasks::{record_link, step_pages};
use tisty_core::model::{Record, RecordKind, RecordStage, Step, StepStage};

use super::shown::{Shown, listed_by};
use super::{Reading, Told, step_stage};
use crate::mcp::kept::layer_refs::Refs;
use crate::mcp::kept::naming_tasks::{UNPATHED, kept_here};
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::shown::when;
use crate::mcp::tasks::reference_reading;
use crate::mcp::tasks::reference_reading::Most;
use crate::mcp::tasks::task_reading::Asked;
use crate::mcp::tasks::task_trail::{Kept, Trail};

const STEP_PAGE_WHOLE_UP_TO: usize = 12_000;

// A branch is not an open PR: each counts apart on its step.
fn counted_as(key: &str, one: &Record) -> bool {
    match key {
        "prs" => one.kind == RecordKind::Pr && !one.is_branch(),
        "branches" => one.is_branch(),
        "issues" => one.kind == RecordKind::Issue,
        _ => one.kind == RecordKind::Pending,
    }
}

impl Reading<'_> {
    fn open_records(&self, step: &Step, which: impl Fn(&Record) -> bool) -> usize {
        self.task
            .records
            .iter()
            .filter(|one| one.step == Some(step.id) && which(one) && one.stage.open())
            .count()
    }

    fn step_line(&self, refs: &Refs, step: &Step) -> (String, Value) {
        let stage = self.task.stage_of(step);
        let mut kept =
            json!({ "ref": refs.of_id(step.id), "text": step.text, "stage": step_stage(stage) });
        let mut told = format!(
            "\n- {} [{}] {}",
            refs.of_id(step.id),
            step_stage(stage),
            step.text
        );
        if let Some(dropped) = &step.dropped {
            let why = kept_here(&dropped.why);
            told.push_str(&format!(" — discarded: {why}"));
            kept["why"] = json!(why);
        }
        if step.done && step.by_agent {
            kept["by_agent"] = json!(true);
            told.push_str(" (ticked by an agent)");
        }
        if self.task.important(step.id).is_some() {
            kept["important"] = json!(true);
            told.push_str(" (important)");
        }
        let corrected = self.step_corrected(step.id);
        if !corrected.is_empty() {
            told.push_str(&format!(" ({})", corrected.join(", ")));
            kept["corrected"] = json!(corrected);
        }
        if step.open() {
            self.step_pr_marks(step, &mut told, &mut kept);
        }
        let mut counts = Vec::new();
        for (key, word) in [
            ("prs", "open PR(s)"),
            ("branches", "branch(es) with no PR"),
            ("issues", "open issue(s)"),
            ("pending", "pending item(s)"),
        ] {
            let open = self.open_records(step, |one| counted_as(key, one));
            if open > 0 {
                kept[key] = json!(open);
                counts.push(format!("{open} {word}"));
            }
        }
        let referred = self.referred().put_on(step.id);
        if referred > 0 {
            kept["references"] = json!(referred);
            counts.push(format!("{referred} reference(s)"));
        }
        let on_it = self.notes_on(Some(step.id));
        let notes = on_it.len();
        if notes > 0 {
            kept["notes"] = json!(notes);
            counts.push(format!("{notes} note(s)"));
        }
        let key = on_it
            .iter()
            .filter(|one| self.task.important(one.id).is_some())
            .count();
        if key > 0 {
            kept["key"] = json!(key);
            counts.push(format!("{key} key"));
        }
        if step.paged {
            kept["page"] = json!(true);
        }
        if !counts.is_empty() {
            told.push_str(&format!("; {}", counts.join(", ")));
        }
        (told, kept)
    }

    // An open step whose PRs all closed, or whose words name a PR no record holds, says so: what
    // it asks may be done already, or its PR is missing from the task.
    fn step_pr_marks(&self, step: &Step, told: &mut String, kept: &mut Value) {
        let prs: Vec<&Record> = self
            .task
            .records
            .iter()
            .filter(|one| one.step == Some(step.id) && one.kind == RecordKind::Pr)
            .filter(|one| !one.is_branch())
            .collect();
        if !prs.is_empty() && prs.iter().all(|one| !one.stage.open()) {
            let all = |stage: RecordStage| prs.iter().all(|one| one.stage == stage);
            let (word, said) = match (all(RecordStage::Merged), all(RecordStage::Discarded)) {
                (true, _) => ("merged", "its PR merged"),
                (_, true) => ("discarded", "its PR discarded"),
                _ => ("closed", "its PRs merged or discarded"),
            };
            told.push_str(&format!(" ({said})"));
            kept["prs_closed"] = json!(word);
        }
        let held: Vec<u64> = self
            .task
            .records
            .iter()
            .filter(|one| one.kind == RecordKind::Pr)
            .filter_map(|one| one.url.as_deref().and_then(record_link::pull_number))
            .collect();
        let unrecorded: Vec<u64> = record_link::pulls_named(&step.text)
            .into_iter()
            .filter(|number| !held.contains(number))
            .collect();
        if !unrecorded.is_empty() {
            let named: Vec<String> = unrecorded.iter().map(|one| format!("PR #{one}")).collect();
            told.push_str(&format!(
                " (names {} with no record: file it with `task_note` `record` on this step)",
                named.join(", ")
            ));
            kept["unrecorded_prs"] = json!(unrecorded);
        }
    }

    pub(super) fn steps_part(&self, refs: &Refs, shown: Shown, told: &mut Told) -> usize {
        let count = self.task.step_count();
        let mut left = Map::new();
        let mut lines = Vec::new();
        let mut text = String::new();
        let mut open_shown = 0;
        let mut open_left = 0;
        for step in &self.task.steps {
            let stage = self.task.stage_of(step);
            let listed = match stage {
                StepStage::Done => shown.done,
                StepStage::Discarded => shown.discarded,
                _ if open_shown < shown.open_steps => {
                    open_shown += 1;
                    true
                }
                _ => {
                    open_left += 1;
                    false
                }
            };
            if listed {
                let (said, kept) = self.step_line(refs, step);
                text.push_str(&said);
                lines.push(kept);
            }
        }
        let done_left = if shown.done { 0 } else { count.done };
        let discarded_left = if shown.discarded { 0 } else { count.discarded };
        for (key, n) in [
            ("done", done_left),
            ("discarded", discarded_left),
            ("open", open_left),
        ] {
            if n > 0 {
                left.insert(key.into(), json!(n));
            }
        }
        let discarded = match count.discarded {
            0 => String::new(),
            n => format!(", {n} discarded"),
        };
        told.text.push_str(&format!(
            "\n\nSteps, {} of {} done{discarded}; `ref` opens one:",
            count.done, count.all
        ));
        told.text.push_str(&text);
        if !left.is_empty() {
            let named: Vec<String> = left.iter().map(|(key, n)| format!("{n} {key}")).collect();
            told.text.push_str(&format!(
                "\n({} not listed here; {}.)",
                named.join(", "),
                listed_by(shown, "every step")
            ));
            told.whole.insert("steps_left".into(), Value::Object(left));
        }
        told.whole.insert("steps".into(), json!(lines));
        open_shown
    }

    /// `noted` is whether its notes come with it; a full read asked for every note already holds them.
    pub(super) fn step_detail(
        &self,
        refs: &Refs,
        step: &Step,
        widened: Option<Asked>,
        noted: bool,
    ) -> Told {
        let mut told = Told::new();
        let (line, mut kept) = self.step_line(refs, step);
        told.text
            .push_str(line.trim_start_matches('\n').trim_start_matches("- "));
        if let Some(dropped) = &step.dropped {
            let by = self.who(&dropped.by, dropped.via.as_deref(), dropped.at);
            kept["discarded"] = json!(when(dropped.at));
            if let Some(by) = by {
                kept["discarded_by"] = json!(by);
            }
        }
        let held = self.state.step_page(self.task.id, step.id);
        if held.is_none()
            && self.task.is_open()
            && let Some(file) = step_pages::step_page_named(self.state, self.task.id, step.id)
        {
            told.text.push_str(&format!(
                "\n\nIt has no page yet: `doc_edit` (`mode: \"append\"`) with `doc` {file:?} makes it."
            ));
            kept["page"] = json!({ "file": file, "made": false });
        }
        if let Some(page) = held
            && let Ok(body) = docs::read(&self.paths.docs(), &page.file)
        {
            let print = attach::printed(body.as_bytes());
            match body.chars().count() > STEP_PAGE_WHOLE_UP_TO {
                false => {
                    kept["page"] = json!({ "file": page.file, "body": body, "print": print });
                    told.text
                        .push_str(&format!("\n\nIts page:\n{}", body.trim_end()));
                }
                true => {
                    let outline = docs::outlined(&body);
                    told.text.push_str(&format!(
                        "\n\nIts page holds {} characters, so here are its sections rather than \
                         the whole of it: `workspace_read` with `doc` {:?} and a `section` brings one.\n{}",
                        body.chars().count(),
                        page.file,
                        outline
                            .iter()
                            .map(|one| serde_json::to_string(one).unwrap_or_default())
                            .collect::<Vec<_>>()
                            .join("\n")
                    ));
                    kept["page"] = json!({ "file": page.file, "whole": false, "outline": outline, "print": print });
                }
            }
        }
        let records: Vec<&Record> = self
            .records_of(|_| true)
            .into_iter()
            .filter(|one| one.step == Some(step.id))
            .collect();
        if !records.is_empty() {
            told.text.push_str("\n\nIts records:");
            let mut lines = Vec::new();
            for record in records {
                let (said, one) = self.record_detail(refs, record);
                told.text.push_str(&said);
                lines.push(one);
            }
            kept["records"] = json!(lines);
        }
        let most = Most {
            put: usize::MAX,
            in_words: if noted {
                reference_reading::OF_A_KIND
            } else {
                0
            },
        };
        if let Some(section) = self.referred().on_a_step(refs, step.id, most) {
            told.text.push_str(&section.text);
            for (key, one) in section.whole {
                kept[key] = one;
            }
        }
        let notes = self.notes_on(Some(step.id));
        if noted {
            let window = self.notes_window(&notes, widened, None, false);
            let mut held = Value::Object(Map::new());
            window.structured(&mut held);
            window.counted(&mut held, UNPATHED);
            if let Value::Object(held) = held {
                for (key, one) in held {
                    kept[key] = one;
                }
            }
            told.text.push_str(&window.told(UNPATHED));
        } else if !notes.is_empty() {
            told.text
                .push_str("\n\nIts notes read above, among every note of the task.");
        }
        if let Value::Object(kept) = kept {
            told.whole = kept;
        }
        told
    }

    // Only a step read by its `ref`: a full read already brings the task's whole trail.
    pub(super) fn step_trail(&self, step: &Step, told: &mut Told) -> Result<(), Refused> {
        let log = self.log_read()?;
        let kept = Kept::under_its_page(step.id);
        let trail = Trail::kept(self.state, log, self.task, self.store.device(), 0, kept);
        if trail.pages.is_empty() {
            return Ok(());
        }
        let mut held = Value::Object(Map::new());
        trail.put(&mut held);
        if let Value::Object(held) = held {
            told.whole.extend(held);
        }
        told.text.push_str(&trail.told());
        Ok(())
    }
}
