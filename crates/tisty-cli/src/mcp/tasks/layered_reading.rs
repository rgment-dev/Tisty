mod answered;
mod index;
mod next_up;
mod notes;
mod shown;
mod steps;

use super::reference_reading::Listed;
use super::task_reading::clipped;
use crate::mcp::kept::hands::whose;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::layer_refs::Refs;
use crate::mcp::kept::refused::Refused;
use records::record_rank;
use serde_json::{Map, Value};
use tisty_core::api::documents::docs;
use tisty_core::api::tasks::story;
use tisty_core::api::tasks::task_docs;
use tisty_core::model::{Record, RecordStage, StepStage, Task};
use tisty_core::{Paths, State, Store};

pub(in crate::mcp) use answered::{Wanted, read};
use shown::{EVERYTHING, Shown, listed_by};

#[path = "layered_corrections.rs"]
mod corrections;
#[path = "layered_finished.rs"]
mod finished;
#[path = "layered_full.rs"]
mod full;
#[path = "layered_keys.rs"]
mod keys;
#[path = "layered_parts.rs"]
mod parts;
#[path = "layered_records.rs"]
mod records;

const INDEX_AT_MOST: usize = 8_000;
// Open steps first, then the open parts with nothing to alert, share these lines.
const OPEN_STEPS_SHOWN: usize = 25;
const OPEN_STEPS_AT_LEAST: usize = 5;
const OPEN_RECORDS_SHOWN: usize = 25;
const OPEN_RECORDS_AT_LEAST: usize = 5;
const IMPORTANT_SHOWN: usize = 25;
const PART_KEYS_SHOWN: usize = 10;
const PART_KEYS_NARROW: usize = 3;
const DONE_WHEN_SHOWN_UP_TO: usize = 1_000;
const DESCRIPTION_SHOWN_UP_TO: usize = 1_000;
// A full read keeps this much for the trail, whatever the pages take.
const TRAIL_AT_LEAST: usize = 1_500;
// What closes a full read past its pages and trail, and what the answer adds around it.
const FULL_TAIL: usize = 400;
const PAGES_LEFT_NAMED: usize = 25;
const LATEST_NOTE_AT_MOST: usize = 1_000;
const DIGEST_IN_INDEX: usize = 1_500;
const CLOSED_RECORDS_WHEN_FINISHED: usize = 10;
const LINKED_SHOWN: usize = 10;
const LINKED_AT_LEAST: usize = 3;
// A marked note is named by its first line, up to this many characters.
const KEY_NOTE_UP_TO: usize = 200;
// A part's state on its line in the mother: its first line, then narrower, then only `(old)`.
const PART_STATE_UP_TO: usize = 120;
const PART_STATE_NARROW: usize = 60;
// Said in both forms, since some clients hand the agent only the structured one.
const INDEX_FOOT: &str = "This index holds the state, steps, records (`prs`, `issues`) and references: `ref` opens a step, \
                          record, note or reference, and `view: \"trail\"` the history.";

pub(in crate::mcp) struct Reading<'a> {
    pub(in crate::mcp) paths: &'a Paths,
    pub(in crate::mcp) state: &'a State,
    pub(in crate::mcp) store: &'a Store,
    pub(in crate::mcp) task: &'a Task,
    pub(in crate::mcp) brief: Value,
    pub(in crate::mcp) asked: &'a [String],
    /// The log and the task's own trail, read once and only when a read needs them.
    pub(in crate::mcp) log: std::cell::OnceCell<Option<Vec<tisty_core::Event>>>,
    pub(in crate::mcp) story: std::cell::OnceCell<Option<story::Story>>,
    /// What it leans on, gathered from its words and its pages once for a whole read.
    pub(in crate::mcp) referred: std::cell::OnceCell<Listed>,
}

pub(in crate::mcp) fn step_stage(stage: StepStage) -> &'static str {
    match stage {
        StepStage::Todo => "todo",
        StepStage::Doing => "doing",
        StepStage::Done => "done",
        StepStage::Said => "said",
        StepStage::Discarded => "discarded",
    }
}

pub(in crate::mcp) fn record_stage(stage: RecordStage) -> &'static str {
    match stage {
        RecordStage::Open => "open",
        RecordStage::Failed => "failed",
        RecordStage::Fixed => "fixed",
        RecordStage::Merged => "merged",
        RecordStage::Solved => "solved",
        RecordStage::Discarded => "discarded",
    }
}

// A pull request with no link yet is a branch: its stage shows, and so does that no PR is open.
pub(in crate::mcp) fn record_label(record: &Record) -> String {
    match (record.is_branch(), record.stage) {
        (true, RecordStage::Open) => "branch, no PR".to_string(),
        (true, stage) => format!("{}, branch, no PR", record_stage(stage)),
        // A fixed PR read alone looks closed; it is the failed one, passing again and still open.
        (false, RecordStage::Fixed) => "fixed (failed before, open)".to_string(),
        (false, stage) => record_stage(stage).to_string(),
    }
}

#[derive(Clone)]
struct Told {
    text: String,
    whole: Map<String, Value>,
}

impl Told {
    fn new() -> Self {
        Self {
            text: String::new(),
            whole: Map::new(),
        }
    }

    fn size(&self) -> usize {
        self.text.chars().count().max(
            Value::Object(self.whole.clone())
                .to_string()
                .chars()
                .count(),
        )
    }
}

impl Reading<'_> {
    fn wants(&self, key: &str) -> bool {
        self.asked.is_empty() || self.asked.iter().any(|one| one == key)
    }

    fn named(&self, key: &str) -> bool {
        self.asked.iter().any(|one| one == key)
    }

    fn who(
        &self,
        by: &tisty_core::DeviceId,
        via: Option<&str>,
        at: jiff::Timestamp,
    ) -> Option<String> {
        whose(self.state, by, via, at, self.store.device())
    }

    fn page_body(&self) -> Option<(String, String)> {
        let owner = task_docs::owner(self.state, self.task.id);
        let kept = task_docs::of(self.state, owner)?;
        let body = docs::read(&self.paths.docs(), &kept.file).ok()?;
        Some((kept.file.clone(), body))
    }

    // A step handed on leaves its notes and records here, still naming it: they read as the task's.
    fn on_a_step(
        &self,
        step: Option<tisty_core::model::StepId>,
    ) -> Option<tisty_core::model::StepId> {
        step.filter(|one| self.task.step(*one).is_some())
    }

    fn referred(&self) -> &Listed {
        self.referred
            .get_or_init(|| Listed::of(self.paths, self.state, self.task))
    }
}

#[cfg(test)]
#[path = "layered_reading_test.rs"]
mod tests;
