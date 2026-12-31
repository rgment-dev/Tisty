use serde_json::{Value, json};
use tisty_core::Paths;

use super::proposed::{IdeaTaken, proposed};
use super::said_done::SAID_DONE_WAY_OUT;
use crate::mcp::kept::asked::{Takes, only_what_it_takes, short_and_plain, text};
use crate::mcp::kept::dropped_tasks;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::shown::said;
use crate::mcp::kept::telling::told;

/// Eight tasks in one call instead of eight calls: what the door costs an agent is mostly the
/// conversation it has to send again each time, not the writing.
pub(in crate::mcp) fn propose(
    paths: &Paths,
    taken: Option<&Takes>,
    args: &Value,
    idea_taken: IdeaTaken,
) -> Result<Value, Refused> {
    let Some(many) = args.get("tasks") else {
        if text(args, "title").is_none() {
            return Err(Refused::Tool(
                "send a `title` for one task, or `tasks` for several.".into(),
            ));
        }
        return proposed(paths, taken, args, idea_taken);
    };
    let Some(many) = many.as_array() else {
        return Err(Refused::Tool(
            "`tasks` is a list of what you want to propose. One on its own needs no list at all."
                .into(),
        ));
    };
    if let Some(beside) = args
        .as_object()
        .and_then(|all| all.keys().find(|key| *key != "tasks"))
    {
        return Err(Refused::Tool(format!(
            "with `tasks`, every field goes inside each task, so `{beside}` beside them would be \
             lost. Nothing was written."
        )));
    }
    if many.is_empty() {
        return Err(Refused::Tool(
            "`tasks` came empty, so nothing was written.".into(),
        ));
    }
    if many.len() > DRAFTS_AT_MOST {
        return Err(Refused::Tool(format!(
            "{} is more than the {DRAFTS_AT_MOST} tasks one call takes. Send them in rounds.",
            many.len()
        )));
    }
    if many.iter().any(|one| !one.is_object()) {
        return Err(Refused::Tool(
            "every entry in `tasks` is a task of its own, written the same way a single one is."
                .into(),
        ));
    }

    let mut done: Vec<Value> = Vec::with_capacity(many.len());
    let (mut written, mut already, mut turned) = (0, 0, 0);
    for one in many {
        match one_of_many(paths, taken, one, idea_taken) {
            Ok(said) => {
                let mut kept = said
                    .get("structuredContent")
                    .cloned()
                    .unwrap_or(Value::Null);
                if let Some(fields) = kept.as_object_mut() {
                    fields.remove("said");
                    if fields.get("title").is_none_or(Value::is_null) {
                        fields.insert("title".into(), json!(text(one, "title")));
                    }
                }
                if kept.get("proposed") == Some(&json!(true)) {
                    written += 1;
                } else if kept.get("dropped_alike").is_some() {
                    turned += 1;
                } else {
                    already += 1;
                }
                done.push(kept);
            }
            Err(Refused::Tool(said) | Refused::Unable(said) | Refused::Missing(said)) => {
                turned += 1;
                done.push(json!({
                    "title": text(one, "title"),
                    "proposed": false,
                    "refused": said,
                }));
            }
            Err(other) => return Err(other),
        }
    }

    let stepped = done
        .iter()
        .filter(|one| {
            one.get("steps")
                .and_then(Value::as_u64)
                .is_some_and(|n| n > 0)
        })
        .count();
    Ok(told(
        format!(
            "{written} written, {already} already there, {turned} turned away.\n{}{}",
            done.iter()
                .map(|one| match one.get("refused").and_then(Value::as_str) {
                    Some(why) => format!("{} — {why}", said(one, "title")),
                    None => {
                        let id = one
                            .get("id")
                            .and_then(Value::as_str)
                            .map_or_else(String::new, |id| format!(" [{id}]"));
                        let idea = match one.get("from_idea").is_some() {
                            true => ", and the idea it came from left the Ideas sheet",
                            false => "",
                        };
                        let parts = match one.get("parts_from_ideas").and_then(Value::as_u64) {
                            Some(n) => {
                                format!(
                                    ", and {n} idea(s) its parts came from left the Ideas sheet"
                                )
                            }
                            None => String::new(),
                        };
                        let hidden = if one.get("hidden").is_some() {
                            ", already created and put out of sight by the person".to_string()
                        } else if one.get("erased").is_some() {
                            ", already created and erased by the person".to_string()
                        } else if let Some(card) = one.get("dropped_alike") {
                            format!(
                                ", not written: {} `again` creates it anyway",
                                dropped_tasks::told(card)
                            )
                        } else if one.get("collided").is_some() {
                            ", not written: a part's source got a task meanwhile".to_string()
                        } else if let Some(day) = one.get("closed") {
                            format!(
                                ", already created and closed on {}",
                                day.as_str().unwrap_or_default()
                            )
                        } else if let Some(day) = one.get("said_on").and_then(Value::as_str) {
                            format!(
                                ", already there and said {} on {day}, waiting for the person: \
                                 {SAID_DONE_WAY_OUT}",
                                said(one, "said_as")
                            )
                        } else if one["proposed"] == json!(false) {
                            ", already there".to_string()
                        } else {
                            String::new()
                        };
                        let gone = match one.get("overdue") == Some(&json!(true)) {
                            true => ", past its deadline already, so read as overdue",
                            false => "",
                        };
                        let referred = refs_named(one);
                        format!(
                            "{:?}{id}{hidden}{gone}{idea}{parts}{referred}",
                            said(one, "title")
                        )
                    }
                })
                .collect::<Vec<_>>()
                .join("\n"),
            match stepped {
                0 => String::new(),
                n => format!(
                    "\n{n} of them carry steps: tick each with `task_edit_steps` as you do it, add a round still planned as steps, and `task_resolve` (`outcome: \"done\"`) once the whole task is done."
                ),
            },
        ),
        json!({ "tasks": done, "written": written, "refused": turned }),
    ))
}

fn refs_named(one: &Value) -> String {
    let named: Vec<String> = one["references_set"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| {
            let at = one["ref"].as_str()?;
            Some(format!("{at} {:?}", one["title"].as_str().unwrap_or("")))
        })
        .collect();
    match named.is_empty() {
        true => String::new(),
        false => format!(", with {}", named.join(", ")),
    }
}

const DRAFTS_AT_MOST: usize = 32;

/// A misspelt argument would otherwise be dropped in silence, teaching the model nothing.
pub(in crate::mcp) fn one_of_many(
    paths: &Paths,
    taken: Option<&Takes>,
    one: &Value,
    idea_taken: IdeaTaken,
) -> Result<Value, Refused> {
    only_what_it_takes("task_create", taken, one)?;
    short_and_plain(one)?;
    if one.get("tasks").is_some() {
        return Err(Refused::Tool(
            "a task inside `tasks` cannot carry `tasks` of its own.".into(),
        ));
    }
    proposed(paths, taken, one, idea_taken)
}
