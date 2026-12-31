use serde_json::{Value, json};
use tisty_core::api::tasks::references::{Gathered, RefId};
use tisty_core::model::{StepId, TaskId};

use super::{How, Plan};
use crate::mcp::kept::layer_refs::{Refs, referred_names};
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::telling::told;
use crate::mcp::tasks::reference_reading::{fields_of, label_of, what_of};

/// What an answer tells of the references: in words, as they stand and as they were.
struct Said {
    lines: Vec<String>,
    set: Vec<Value>,
    before: Vec<Value>,
}

impl<'a> Plan<'a> {
    // Under each task's name once, since a new mother can bring them for every part.
    pub(super) fn put_on_new(&self, whole: TaskId) -> Result<(String, Vec<Value>), Refused> {
        let mut set = self.said()?.set;
        let mut told = String::new();
        let mut last = None;
        for (one, entry) in self.done.iter().zip(&mut set) {
            if last == Some(one.task) {
                told.push(';');
            } else {
                if !told.is_empty() {
                    told.push('.');
                }
                told.push_str(&match one.task == whole {
                    true => " Its references:".to_string(),
                    false => format!(" References of its part {:?}:", self.task(one.task)?.title),
                });
                last = Some(one.task);
            }
            if one.task != whole {
                entry["task"] = json!(one.task.to_string());
            }
            let word = |key: &str| entry[key].as_str().unwrap_or_default().to_string();
            told.push_str(&format!(
                " {} [{}] {:?}",
                word("ref"),
                word("kind"),
                word("title")
            ));
            if entry.get("step").is_some() {
                told.push_str(&format!(" (step {})", word("step")));
            }
        }
        if !told.is_empty() {
            told.push('.');
        }
        Ok((told, set))
    }

    pub(super) fn told(&self, id: TaskId) -> Result<Value, Refused> {
        let task = self.task(id)?;
        let Said { lines, set, before } = self.said()?;
        let mut kept = json!({ "id": id.to_string(), "title": task.title });
        if !set.is_empty() {
            kept["references_set"] = json!(set);
        }
        if !before.is_empty() {
            kept["was"] = json!({ "references": before });
        }
        let said = match lines.as_slice() {
            [one] => format!("On {:?}: {one}", task.title),
            many => format!("On {:?}:\n- {}", task.title, many.join("\n- ")),
        };
        Ok(told(said, kept))
    }

    /// Each reference as the answer tells it: in words, as it stands now and as it was.
    fn said(&self) -> Result<Said, Refused> {
        let mut lines = Vec::new();
        let mut set = Vec::new();
        let mut before = Vec::new();
        for one in &self.done {
            let task = self.task(one.task)?;
            let refs = Refs::of(task);
            if let How::Recorded(record) = one.how {
                let at = refs.of_id(record);
                let named = task.record(record).map_or(String::new(), |one| {
                    one.url.clone().unwrap_or_else(|| one.title.clone())
                });
                lines.push(format!(
                    "{named} is already {at} of this task, a record: nothing was added."
                ));
                set.push(json!({ "recorded": at }));
                continue;
            }
            if let How::Joined(was, from) = &one.how
                && task.record(one.id).is_some()
            {
                let at = refs.of_id(one.id);
                let left = self.task(*from)?;
                lines.push(format!(
                    "took off {}: {:?} keeps it already, as its record {at}.",
                    kind_and_label(was),
                    task.title
                ));
                set.push(json!({ "recorded": at, "task": one.task.to_string() }));
                let had = referred_names(&[was.id])
                    .remove(&was.id)
                    .unwrap_or_default();
                before.push(fields_of(was, &had, &Refs::of(left)));
                continue;
            }
            let own: Vec<RefId> = task.referred.iter().map(|one| one.id).collect();
            let now = self.standing(one.task, one.id);
            let shown = now.clone().or(match &one.how {
                How::Removed(was) => Some(was.clone()),
                _ => None,
            });
            let Some(shown) = shown else { continue };
            let name = |id: RefId, held: &[RefId]| {
                let all: Vec<RefId> = held.iter().copied().chain([id]).collect();
                referred_names(&all).remove(&id).unwrap_or_default()
            };
            let at = name(one.id, &own);
            let step = |id: Option<StepId>| match id {
                Some(id) => format!("step {}", refs.of_id(id)),
                None => "the task".to_string(),
            };
            let what = format!("{at} {}", kind_and_label(&shown));
            let mut entry = fields_of(&shown, &at, &refs);
            let mut line = match &one.how {
                How::Added => format!("added {what}, on {}.", step(shown.step)),
                How::Updated(_) => format!(
                    "changed {at}: it is {} now, on {}.",
                    kind_and_label(&shown),
                    step(shown.step)
                ),
                How::Same => format!("{what} was there already, just so: nothing changed."),
                How::StaysOnTheTask => format!(
                    "{what} already sits on the task, so it stays there: `change_references` \
                     (`ref`, `step`) moves it."
                ),
                How::Raised(was) => {
                    entry["raised"] = json!(true);
                    format!(
                        "{what} was on {}; it serves both steps, so it sits on the task now.",
                        step(was.step)
                    )
                }
                How::Retargeted(was) => {
                    let had = name(was.id, &own);
                    entry["was_ref"] = json!(had);
                    format!(
                        "{} points at {} now; its `ref` is {at}, not {had}.",
                        label_of(&shown),
                        what_of(&shown)
                    )
                }
                How::Carried(_, from) | How::Joined(_, from) => {
                    entry["task"] = json!(one.task.to_string());
                    let was_there = matches!(one.how, How::Joined(..));
                    format!(
                        "{what} moved from {:?} to {:?} [{}], on {}{}.",
                        self.task(*from)?.title,
                        task.title,
                        one.task,
                        step(shown.step),
                        if was_there {
                            ", which had it already"
                        } else {
                            ""
                        }
                    )
                }
                How::Removed(was) => {
                    let theirs = was
                        .by
                        .as_ref()
                        .is_some_and(|by| !self.state.assistants.contains(by));
                    match theirs {
                        true => format!("took off {what}, which the person had put there."),
                        false => format!("took off {what}."),
                    }
                }
                How::Recorded(_) => continue,
            };
            if let Some(seen) = one.seen {
                entry["reads_as"] = json!(seen);
                line.push_str(&format!(
                    " Its address reads as a {seen}: if so, `change_references` (`ref`, `kind`) \
                     sets it right."
                ));
            }

            match &one.how {
                How::Updated(was)
                | How::Raised(was)
                | How::Retargeted(was)
                | How::Carried(was, _)
                | How::Joined(was, _)
                | How::Removed(was) => {
                    let from = match one.how {
                        How::Carried(_, from) | How::Joined(_, from) => from,
                        _ => one.task,
                    };
                    let refs = Refs::of(self.task(from)?);
                    before.push(fields_of(was, &name(was.id, &own), &refs));
                }
                _ => {}
            }
            if !matches!(one.how, How::Removed(_)) {
                set.push(entry);
            }
            lines.push(line);
        }
        Ok(Said { lines, set, before })
    }
}

fn kind_and_label(one: &Gathered) -> String {
    format!("[{}] {:?}", one.kind.name(), label_of(one))
}
