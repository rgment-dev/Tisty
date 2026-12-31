use serde_json::{Map, Value, json};
use tisty_core::api::documents::{attach, docs};
use tisty_core::api::tasks::up_next::{Ahead, InLine};
use tisty_core::api::tasks::{mother, task_docs};
use tisty_core::model::LogEntry;

use super::shown::{Shown, narrower};
use super::{
    DESCRIPTION_SHOWN_UP_TO, DONE_WHEN_SHOWN_UP_TO, IMPORTANT_SHOWN, INDEX_FOOT,
    LATEST_NOTE_AT_MOST, OPEN_STEPS_SHOWN, Reading, Told, keys,
};
use crate::mcp::kept::layer_refs::Refs;
use crate::mcp::kept::naming_tasks;
use crate::mcp::kept::naming_tasks::{UNPATHED, facts_line, kept_here, named_task};
use crate::mcp::kept::parting::WHOLE_UP_TO;
use crate::mcp::tasks::reference_reading::Most;
use crate::mcp::tasks::task_reading::{ASKED_AT_MOST, Asked, Notes, clipped, weight};
use crate::mcp::tasks::task_state::Stated;
use crate::mcp::tasks::{leading, reference_reading};

impl Reading<'_> {
    /// The notes' weights the index tells, so a reader picks `notes: 0` or `full` knowing the cost.
    pub(super) fn foot(&self) -> (String, Value) {
        let on_task = self.notes_on(None);
        let all: Vec<&LogEntry> = self.task.journal().collect();
        let on_steps = all.len() - on_task.len();
        let chars = weight(&all);
        let notes = match (on_task.len(), on_steps) {
            (0, 0) => "It has no notes yet.".to_string(),
            (task, 0) => format!("Its notes: {task} on the task, {chars} characters"),
            (0, steps) => format!("Its notes: {steps} on its steps, {chars} characters"),
            (task, steps) => {
                format!(
                    "Its notes: {task} on the task and {steps} on its steps, {chars} characters"
                )
            }
        };
        let notes = match all.is_empty() {
            true => notes,
            false => format!(
                "{notes}; `notes: 0` brings them whole up to {}, past that one line each.",
                WHOLE_UP_TO
            ),
        };
        let said = format!(
            "{INDEX_FOOT} {notes} `full: true` adds each step's page and the trail, in {} \
             characters unless `chars` asks up to {ASKED_AT_MOST}.",
            WHOLE_UP_TO
        );
        let weights = json!({ "notes": on_task.len(), "on_steps": on_steps, "notes_chars": chars });
        (said, weights)
    }

    fn head(
        &self,
        refs: &Refs,
        widened: Option<Asked>,
        ahead: Option<InLine>,
        page: Option<&(String, String)>,
        lines: &[mother::PartLine],
    ) -> (Told, Told) {
        let mut top = Told::new();
        let mut bottom = Told::new();
        if let Value::Object(brief) = &self.brief {
            top.whole.extend(brief.clone());
        }
        let mut named = named_task(self.state, self.task);
        if !self.task.is_open() {
            let notice = format!(
                "{} — {}: it reads as it ended, and nothing on it changes",
                naming_tasks::standing(self.task),
                naming_tasks::how_it_ended(self.task)
            );
            named.push_str(&format!(" ({notice})"));
            top.whole.insert("notice".into(), json!(notice));
        }
        top.text.push_str(&named);
        top.text.push_str(&facts_line(&self.brief));
        if self.wants("up_next")
            && let Some(ahead) = ahead
        {
            self.up_next(refs, ahead, &mut top);
        }
        if self.wants("up_next") {
            self.ready_to_say_done(lines, ahead, &mut top);
        }

        let turned = mother::state_of(self.state, self.task);
        let stated = (self.wants("state") || self.wants("journal"))
            .then(|| Stated::of(self.paths, self.state, self.task, None).in_layers(turned))
            .filter(|_| turned != mother::StateOf::Hidden);
        // Asked for all of them, the notes are the whole journal's, those on its steps too.
        let every = matches!(widened, Some(Asked::All { .. }));
        let task_notes = match every {
            true => self.task.journal().collect(),
            false => self.notes_on(None),
        };
        let after = stated.as_ref().and_then(Stated::after);
        let notes = self.notes_window(&task_notes, widened, after, every);
        if let Some(stated) = stated.as_ref().filter(|_| self.wants("state")) {
            let mut held = Value::Object(Map::new());
            stated.structured(&mut held, &notes);
            if let Some(state) = held.get("state") {
                top.whole.insert("state".into(), state.clone());
            }
            top.text.push_str(&stated.told(&notes));
        }
        if self.wants("state")
            && self.task.is_open()
            && let Some(lead) = leading::lead_said(self.paths, self.task.id)
        {
            top.text.push_str(&format!("\nLed by {lead}."));
            if lead != "this session" {
                top.text.push_str(&format!(" {}", leading::LED_ELSEWHERE));
            }
            top.whole.insert("lead".into(), json!(lead));
        }
        if self.wants("state") {
            self.parts_closed(lines, &mut top);
        }
        if self.wants("state") {
            self.turns(&mut top);
        }
        if self.wants("description") {
            if let Some(body) = self.task.description.as_deref() {
                let (shown, cut) = match self.named("description") {
                    true => (body.to_string(), false),
                    false => clipped(body, DESCRIPTION_SHOWN_UP_TO),
                };
                top.whole.insert("description".into(), json!(shown));
                top.text.push_str(&format!("\n\n{shown}"));
                if cut {
                    top.whole.insert("description_cut".into(), json!(true));
                    top.text.push_str(
                        "\n(cut; `fields: [\"description\"]` brings the description whole)",
                    );
                }
            }
            if let Some(ready) = page.and_then(|(_, body)| task_docs::ready_when(body)) {
                let (shown, cut) = match self.named("description") {
                    true => (ready, false),
                    false => clipped(&ready, DONE_WHEN_SHOWN_UP_TO),
                };
                top.text.push_str(&format!("\n\nReady when:\n{shown}"));
                top.whole.insert("done_when".into(), json!(shown));
                if cut {
                    top.whole.insert("done_when_cut".into(), json!(true));
                    top.text
                        .push_str("\n(cut; `fields: [\"description\"]` brings it whole)");
                }
            }
        }
        if self.wants("state") {
            self.finished(refs, &notes, &mut top);
        }
        if self.wants("important") {
            let mut important = self.important(refs);
            let marked = important.len();
            important.truncate(IMPORTANT_SHOWN);
            if marked > IMPORTANT_SHOWN {
                bottom
                    .whole
                    .insert("important_left".into(), json!(marked - IMPORTANT_SHOWN));
            }
            if !important.is_empty() {
                bottom.text.push_str("\n\nMarked important:");
                for (said, _) in &important {
                    bottom.text.push_str(said);
                }
                if important.iter().any(|(_, kept)| kept.get("note").is_some()) {
                    bottom
                        .text
                        .push_str("\n(`ref` with a note's id opens it whole.)");
                }
                bottom.whole.insert(
                    "important".into(),
                    json!(
                        important
                            .into_iter()
                            .map(|(_, kept)| kept)
                            .collect::<Vec<_>>()
                    ),
                );
            }
        }
        if self.wants("journal") {
            let mut held = Value::Object(Map::new());
            notes.structured(&mut held);
            notes.counted(&mut held, UNPATHED);
            if let Value::Object(held) = held {
                bottom.whole.extend(held);
            }
            bottom.text.push_str(&notes.told(UNPATHED));
        }
        let links = reference_reading::every_link(self.state, self.task);
        if self.wants("kept") && !links.is_empty() {
            bottom.whole.insert("kept".into(), json!(links));
        }
        (top, bottom)
    }

    // The page is opened apart, so what its assistant notes hold is told beside its name.
    /// `weighed` is what its page holds worth reading first, read once for every narrowing.
    fn document(
        &self,
        page: Option<&(String, String)>,
        weighed: Option<&docs::PageMarks>,
        shown: Shown,
        told: &mut Told,
    ) {
        let Some((file, body)) = page.filter(|_| self.wants("document")) else {
            return;
        };
        let mut document = json!({
            "file": file,
            "print": attach::printed(body.as_bytes()),
        });
        // Named, the page comes whole while a document would, and as stored, as a `doc` read
        // brings it: a body here counts as the page read whole, which a digest then writes over.
        // Past that its outline, never a cut body.
        if self.named("document") {
            let chars = body.chars().count();
            if chars <= WHOLE_UP_TO {
                told.text
                    .push_str(&format!("\n\nIts page, {file:?}:\n{}", body.trim_end()));
                document["body"] = json!(body);
                // The page holds its notes whole, so only the advice to compact them is told beside it.
                let notes = Notes::of(
                    file,
                    body,
                    false,
                    self.task.is_open(),
                    None,
                    (shown.digest_up_to, LATEST_NOTE_AT_MOST),
                    kept_here,
                );
                notes.structured(&mut document);
                told.text.push_str(&notes.told());
                told.whole.insert("document".into(), document);
                return;
            }
            let outline = docs::outlined(body);
            told.text.push_str(&format!(
                "\n\nIts page {file:?} holds {chars} characters, past the {} a read brings whole, \
                 so here are its sections: `workspace_read` with that `doc` and a `section` or \
                 `chars` brings it in parts.\n{}",
                WHOLE_UP_TO,
                outline
                    .iter()
                    .map(|one| serde_json::to_string(one).unwrap_or_default())
                    .collect::<Vec<_>>()
                    .join("\n")
            ));
            document["whole"] = json!(false);
            document["outline"] = json!(outline);
        } else {
            told.text
                .push_str(&keys::page_weighed(file, body, weighed, &mut document));
        }
        let digest = docs::read_notes_before(self.paths.data(), file)
            .filter(|slot| !slot.undone)
            .map(|slot| slot.after);
        let mut notes = Notes::of(
            file,
            body,
            true,
            self.task.is_open(),
            digest,
            (shown.digest_up_to, LATEST_NOTE_AT_MOST),
            kept_here,
        );
        if !shown.latest_note {
            notes = notes.without_latest();
        }
        notes.structured(&mut document);
        told.text.push_str(&notes.told());
        told.whole.insert("document".into(), document);
    }

    /// The index narrowed until it fits `at_most`.
    pub(super) fn index(
        &self,
        refs: &Refs,
        widened: Option<Asked>,
        first: Shown,
        at_most: usize,
    ) -> Told {
        let ahead = tisty_core::api::tasks::up_next::up_next(self.state, self.task);
        let page = self.page_body();
        let part_keys = match self.wants("important") {
            true => self.parts_key_notes(),
            false => Vec::new(),
        };
        let weighed = page
            .as_ref()
            .filter(|_| self.wants("document"))
            .map(|(_, body)| docs::page_marks(body));
        let lines = mother::part_lines(self.state, self.task.id);
        let (top, bottom) = self.head(refs, widened, ahead, page.as_ref(), &lines);
        let named_part = ahead.and_then(|one| match one.what {
            Ahead::Part(id) => Some(id),
            Ahead::Step(_) => None,
        });
        // Each part's trail is read once: for the mother's line and for its own.
        let (mut corrected, fixed) = match self.wants("corrections") || self.wants("parts") {
            true => self.corrections(&lines),
            false => (Told::new(), Default::default()),
        };
        if !self.wants("corrections") {
            corrected = Told::new();
        }
        let more = match self.wants("parts") {
            true => self.parts_more(&lines, &fixed, named_part, first.open_parts),
            false => Default::default(),
        };
        let mut shown = first;
        loop {
            let mut told = top.clone();
            let steps_listed = self.task.is_open() || shown.every_step || self.named("steps");
            let open_steps =
                match self.wants("steps") && steps_listed && !self.task.steps.is_empty() {
                    true => self.steps_part(refs, shown, &mut told),
                    false => 0,
                };
            told.text.push_str(&corrected.text);
            told.whole.extend(corrected.whole.clone());
            if self.wants("parts") {
                // The parts share the room the steps leave, and narrowing them narrows it too.
                let room = match shown.open_steps {
                    usize::MAX => usize::MAX,
                    _ => OPEN_STEPS_SHOWN.saturating_sub(open_steps),
                }
                .min(shown.open_parts);
                let parts_shown = Shown {
                    closed_parts: shown.closed_parts || self.named("parts"),
                    ..shown
                };
                self.parts(&lines, &more, named_part, parts_shown, room, &mut told);
            }
            if self.wants("important") {
                self.parts_key_part(&part_keys, shown, &mut told);
            }
            self.records_parts(refs, shown, &mut told);
            self.references_part(refs, shown, &mut told);
            told.text.push_str(&bottom.text);
            told.whole.extend(bottom.whole.clone());
            if !self.named("kept") && self.wants("references") {
                reference_reading::unsaid_links(self.task, &mut told.whole);
            }
            self.document(page.as_ref(), weighed.as_ref(), shown, &mut told);
            match narrower(shown) {
                Some(next) if told.size() > at_most => shown = next,
                _ => return told,
            }
        }
    }

    fn references_part(&self, refs: &Refs, shown: Shown, told: &mut Told) {
        if !self.wants("references") {
            return;
        }
        let most = match self.named("references") {
            true => Most::EVERY,
            false => shown.referred,
        };
        let pulls_apart = self.wants("prs");
        if let Some(section) = self.referred().on_the_task(refs, most, pulls_apart) {
            told.text.push_str(&section.text);
            told.whole.extend(section.whole);
        }
    }
}
