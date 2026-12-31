use serde_json::{Value, json};
use tisty_core::api::tasks::record_link;
use tisty_core::api::tasks::up_next::{Ahead, InLine};

use super::{Reading, Told};
use crate::mcp::kept::layer_refs::Refs;
use crate::mcp::kept::shown::when;
use crate::mcp::tasks::task_reading::clipped;

/// Beside a step up next that is ticked: an alert on it raised it again.
const TICKED: &str = " (ticked)";
/// The title of the record an alert names beside «Up next».
const RAISED_TITLE_SHOWN_UP_TO: usize = 80;

impl Reading<'_> {
    // A step by its `ref`, or a part by its id with its own step up next, so the mother says where
    // in the part to go on.
    fn ahead_named(&self, refs: &Refs, what: Ahead, why: &str) -> Option<(String, Value)> {
        Some(match what {
            Ahead::Step(id) => {
                let one = self.task.step(id)?;
                let mut kept = json!({ "ref": refs.of_id(id), "text": one.text, "why": why });
                let mut said = format!("{} {:?}", refs.of_id(id), one.text);
                if one.done || one.said {
                    said.push_str(TICKED);
                    kept["ticked"] = json!(true);
                }
                (said, kept)
            }
            Ahead::Part(id) => {
                let part = self.state.tasks.get(&id)?;
                let mut kept = json!({ "part": id.to_string(), "text": part.title, "why": why });
                let mut said = format!("part {id} {:?}", part.title);
                if let Some(step) = tisty_core::api::tasks::up_next::up_next_step(self.state, part)
                {
                    let at = Refs::of(part).of_id(step.id);
                    said.push_str(&format!(" → step {at} {:?}", step.text));
                    kept["step"] = json!({ "ref": at, "text": step.text });
                    if step.done || step.said {
                        said.push_str(TICKED);
                        kept["step"]["ticked"] = json!(true);
                    }
                }
                (said, kept)
            }
        })
    }

    pub(super) fn up_next(&self, refs: &Refs, ahead: InLine, told: &mut Told) {
        let mut why = ahead.why.said().to_string();
        let Some((said, mut kept)) = self.ahead_named(refs, ahead.what, &why) else {
            return;
        };
        // The alert names its record, read where it is held: «open issue #N», or its `ref`.
        if let Some((holder, record)) =
            tisty_core::api::tasks::up_next::raised_by(self.state, self.task, ahead)
        {
            let at = match holder.id == self.task.id {
                true => refs.of_id(record.id),
                false => Refs::of(holder).of_id(record.id),
            };
            let number = record
                .url
                .as_deref()
                .and_then(record_link::read)
                .and_then(|link| link.number);
            let (title, _) = clipped(record.title.trim(), RAISED_TITLE_SHOWN_UP_TO);
            why.push_str(&match number {
                Some(number) => format!(" #{number} {title:?}"),
                None => format!(" {at} {title:?}"),
            });
            if record.step.is_none_or(|step| holder.step(step).is_none()) {
                why.push_str(", on no step of it");
            }
            kept["raised_by"] = json!({ "ref": at, "title": record.title, "number": number });
        }
        let after = match ahead.why {
            tisty_core::api::tasks::up_next::Why::SayDone => {
                ": every step of it is ticked and nothing is left on it; add a round still planned \
                 as steps, or, once the whole task is done, say it done with `task_resolve`"
            }
            _ => "",
        };
        told.text
            .push_str(&format!("\n\nUp next: {said} ({why}){after}"));
        told.whole.insert("up_next".into(), kept);
        self.last_worked(refs, told);
    }

    // Only when what moved last is not what is up next, so the two never read as one answer.
    fn last_worked(&self, refs: &Refs, told: &mut Told) {
        let Some((one, at)) = tisty_core::api::tasks::up_next::last_worked(self.state, self.task)
        else {
            return;
        };
        let Some((said, mut kept)) = self.ahead_named(refs, one.what, one.why.said()) else {
            return;
        };
        let at = when(at);
        told.text
            .push_str(&format!("\nLast worked: {said} (moved {at})"));
        kept["at"] = json!(at);
        told.whole.insert("last_worked".into(), kept);
    }
}
