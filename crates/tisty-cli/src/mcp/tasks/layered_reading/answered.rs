use serde_json::{Value, json};
use tisty_core::api::tasks::mother;
use tisty_core::model::Task;

use super::shown::index_shown;
use super::{INDEX_AT_MOST, Reading, Told, full};
use crate::mcp::kept::layer_refs::{Held, Refs};
use crate::mcp::kept::naming_tasks::named_task;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::{layer_refs, quoting};
use crate::mcp::tasks::task_reading::{budget, widened};

pub(in crate::mcp) enum Wanted<'s> {
    Index,
    Full,
    Ref(&'s str),
}

pub(in crate::mcp) fn read(
    reading: &Reading,
    args: &Value,
    asked: Wanted,
) -> Result<(String, Value), Refused> {
    let refs = Refs::of(reading.task);
    let widened = widened(args)?;
    let told = match asked {
        // Who picked `fields` already reads the index: the foot comes only when asked, as `said`.
        Wanted::Index if !footed(reading.asked) => {
            reading.index(&refs, widened, index_shown(reading.task), INDEX_AT_MOST)
        }
        Wanted::Index => {
            let (foot, weights) = reading.foot();
            // The foot rides in both forms, the weights in the structured one: the room is what is left.
            let room = INDEX_AT_MOST
                .saturating_sub(foot.chars().count() + weights.to_string().chars().count() + 24);
            let mut told = reading.index(&refs, widened, index_shown(reading.task), room);
            told.text.push_str(&format!("\n\n{foot}"));
            told.whole.insert("said".into(), json!(foot));
            told.whole.insert("weights".into(), weights);
            told
        }
        Wanted::Full => full::full(reading, &refs, widened, budget(args))?,
        Wanted::Ref(said) => {
            let found = refs.find(reading.task, said);
            if matches!(found, Some(Held::Step(_) | Held::Record(_)))
                && (args.get("chars").is_some() || args.get("cursor").is_some())
            {
                return Err(Refused::Tool(
                    "`chars` and `cursor` with a `ref` page the text of a note's files; a step or \
                     a record comes whole. Nothing was read."
                        .into(),
                ));
            }
            let mut told = match found {
                Some(Held::Step(step)) => {
                    let mut told = reading.step_detail(&refs, step, widened, true);
                    reading.step_trail(step, &mut told)?;
                    told
                }
                Some(Held::Record(record)) => reading.record_read(&refs, record),
                Some(Held::Note(one)) => reading.note_read(&refs, one, args)?,
                None if let Some(one) = layer_refs::note(reading.task, said) => {
                    reading.note_read(&refs, one, args)?
                }
                None if let Some(one) = reading.referred().called(said) => {
                    let (text, whole) = reading.referred().opened(
                        reading.paths,
                        (reading.state, reading.task),
                        one,
                        &refs,
                        args,
                        reading.store.device(),
                    )?;
                    let mut told = Told::new();
                    told.text = text;
                    if let Value::Object(whole) = whole {
                        told.whole = whole;
                    }
                    told
                }
                None if let Some(part) = part_holding(reading, said) => {
                    return Err(Refused::Tool(format!(
                        "{said:?} is on its part {}: `workspace_read` with that part's id and \
                         this `ref` opens it.",
                        named_task(reading.state, part)
                    )));
                }
                None => {
                    let said = quoting::clip(said);
                    return Err(Refused::Tool(format!(
                        "no step, record, note or reference of {} goes by the ref {said:?}; its \
                         index lists each with its `ref`, and each note with its id.",
                        named_task(reading.state, reading.task)
                    )));
                }
            };
            told.text = format!(
                "On {}: {}",
                named_task(reading.state, reading.task),
                told.text
            );
            told.whole
                .insert("id".into(), json!(reading.task.id.to_string()));
            told
        }
    };
    Ok((told.text, Value::Object(told.whole)))
}

fn part_holding<'a>(reading: &Reading<'a>, said: &str) -> Option<&'a Task> {
    mother::parts_of(reading.state, reading.task.id)
        .into_iter()
        .find(|part| {
            Refs::of(part).find(part, said).is_some()
                || layer_refs::note(part, said).is_some()
                || layer_refs::referred_called(
                    &part.referred.iter().map(|one| one.id).collect::<Vec<_>>(),
                    said,
                )
                .is_some()
        })
}

fn footed(asked: &[String]) -> bool {
    asked.is_empty() || asked.iter().any(|one| one == "said")
}
