use serde_json::{Value, json};
use tisty_core::model::{Task, TaskId};
use tisty_core::{Paths, Pen, State, Store};

use super::drafted::{Drafted, WHOSE, drafted, mothers_list, whose};
use super::let_go::{LET_GO, out_of_sight_again};
use super::planning::steps_fit;
use super::said_done::{SAID_DONE_WAY_OUT, said_done_way_out};
use crate::mcp::kept::asked::{Takes, strings, text};
use crate::mcp::kept::doc_names::linked_task;
use crate::mcp::kept::filed_ideas::Filed;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::naming_tasks::how_it_ended;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::shown::when;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::told;
use crate::mcp::kept::within_reach::marked_as;
use crate::mcp::kept::{dropped_tasks, placing};
use crate::mcp::tasks::reference_items::Items;
use crate::mcp::tasks::{dropped, filed_said, referred, wholes};
use tisty_core::api::tasks::sourced::already;

/// Takes the idea a source names off its sheet, now that it is a task.
pub(in crate::mcp) type IdeaTaken = fn(&Paths, &State, &mut Store, &str) -> Option<Filed>;

fn told_of(title: &str, id: &str, landed: Option<&str>) -> serde_json::Map<String, Value> {
    let mut kept = serde_json::Map::new();
    kept.insert(
        "for_the_person".into(),
        json!(match landed {
            Some(name) => format!("the task {title:?}, in the list {name}"),
            None => format!("the task {title:?}, in the inbox"),
        }),
    );
    kept.insert("link_for_the_person".into(), json!(linked_task(title, id)));
    kept
}

pub(in crate::mcp) fn proposed(
    paths: &Paths,
    taken: Option<&Takes>,
    args: &Value,
    idea_taken: IdeaTaken,
) -> Result<Value, Refused> {
    let Some(title) = text(args, "title") else {
        return Err(Refused::Tool("a task needs a `title`.".into()));
    };
    let Some(for_person) = whose(args)? else {
        return Err(Refused::Tool(format!(
            "a task needs `for`. {WHOSE} Nothing was written."
        )));
    };
    steps_fit(&strings(args, "steps")?)?;
    let referred = Items::on_a_new_one(args)?;
    let (state, mut store) = opened(paths)?;

    let again = args.get("again").and_then(Value::as_bool).unwrap_or(false);
    if let Some(source) = text(args, "source")
        && let Some(held) = already(&state, &source)
        && state.is_erased(held)
        && !again
    {
        return Ok(told(
            "Already a task from that source, and erased since: the person let it go. Nothing \
             was written. Only if they want it back, propose it once more with `again` set."
                .into(),
            json!({ "id": held.to_string(), "proposed": false, "erased": true }),
        ));
    }
    if let Some(source) = text(args, "source")
        && let Some(held) = already(&state, &source)
        && let Some(task) = state.tasks.get(&held).filter(|one| one.hidden)
        && (task.is_open() || !again)
    {
        return Ok(told(
            format!(
                "Already a task from that source, and the person put it out of sight. Nothing \
                 was written. {}",
                out_of_sight_again(task)
            ),
            json!({ "id": null, "title": title, "proposed": false, "hidden": true }),
        ));
    }
    if let Some(source) = text(args, "source")
        && let Some(held) = already(&state, &source)
        && state.tasks.get(&held).is_some_and(Task::is_dropped)
        && !again
    {
        return Ok(told(
            format!(
                "{LET_GO} Nothing was written. Only if they want it back, propose it once more \
                 with `again` set."
            ),
            json!({ "id": null, "title": title, "proposed": false, "let_go": true }),
        ));
    }
    if let Some(source) = text(args, "source")
        && let Some(held) = already(&state, &source)
        && let Some(task) = state.tasks.get(&held).filter(|one| !one.folded())
        && !(again && !task.is_open())
    {
        return Ok(already_from_source(task));
    }
    if !again && let Some(task) = dropped::alike(&state, &title) {
        let card = dropped_tasks::card(&state, task);
        return Ok(told(
            format!(
                "Nothing was written: {} If this is other work, or the person asks for it back, \
                 propose it once more with `again` set, saying in the description how it differs.",
                dropped_tasks::told(&card)
            ),
            json!({ "id": null, "title": title, "proposed": false, "dropped_alike": card }),
        ));
    }

    let whole = wholes::whole_named(&state, args)?;
    let mine = drafted(&state, args, &title, whole, for_person)?;
    let parts = wholes::parts_drafted(&state, taken, args, &mine, again)?;
    let (id, planned) = (mine.id, mine.planned);
    let gone = filed_said::deadline_gone(&mine);
    let tagged = filed_said::tags_said(&mine, for_person);
    let (parted, parts_gone) = filed_said::parts_told(&parts);
    let sourced: Vec<String> = parts.iter().filter_map(|one| one.source.clone()).collect();
    let part_sources: Vec<(String, String)> = parts
        .iter()
        .filter_map(|one| Some((one.title.clone(), one.source.clone()?)))
        .collect();
    let parts_from = sourced.clone();
    let asked = referred_with_parts(id, referred, args, &parts)?;
    let mut ops = mine.ops;
    for one in parts {
        ops.extend(one.ops);
    }
    let referred = referred::on_new(paths, &state, &store, &ops, &asked)?;
    ops.extend(referred.ops);

    let source = text(args, "source");
    let taken = source.clone();
    // Checked again under the lock: two agents reading one thread must not both get through.
    let written = match taken.is_none() && sourced.is_empty() {
        true => store.write_last(ops).map(Some),
        false => store.write_unless(ops, move |events| {
            let held = State::replay(events);
            taken
                .iter()
                .chain(sourced.iter())
                .any(|one| standing(&held, one, again).is_some())
        }),
    }
    .map_err(hitch)?;

    let Some(_) = written else {
        let held = State::replay(&store.read_all().map_err(hitch)?);
        let blocking = source
            .as_deref()
            .and_then(|one| standing(&held, one, again));
        let task = blocking
            .and_then(|id| held.tasks.get(&id))
            .filter(|one| !one.hidden);
        if blocking.is_none()
            && let Some((from, part)) = parts_from.iter().find_map(|one| {
                standing(&held, one, again)
                    .and_then(|id| held.tasks.get(&id))
                    .map(|part| (one, part))
            })
        {
            return Ok(told(
                format!(
                    "A part's source, {from:?}, was proposed meanwhile, as the task {:?} [{}]. \
                     Nothing was written — neither the task nor any of its parts.",
                    part.title, part.id
                ),
                json!({ "id": null, "proposed": false, "collided": part.id.to_string() }),
            ));
        }
        return Ok(told(
            match task {
                Some(task) => format!(
                    "Already a task from that source, as the task {:?} [{}]. Nothing was \
                     written.{}",
                    task.title,
                    task.id,
                    said_done_way_out(task)
                ),
                None => "Already a task from that source. Nothing was written.".into(),
            },
            json!({
                "id": task.map(|one| one.id.to_string()),
                "title": task.map(|one| one.title.clone()),
                "proposed": false,
            }),
        ));
    };
    let from_idea = source
        .as_deref()
        .and_then(|one| idea_taken(paths, &state, &mut store, one));
    let parts_from_ideas: Vec<(String, Filed)> = part_sources
        .iter()
        .filter_map(|(part, source)| {
            let fresh = opened(paths).ok().map(|(now, _)| now);
            let now = fresh.as_ref().unwrap_or(&state);
            idea_taken(paths, now, &mut store, source).map(|one| (part.clone(), one))
        })
        .collect();
    let landed = text(args, "list").or_else(|| {
        mothers_list(&state, whole)
            .and_then(|id| state.lists.get(&id))
            .map(|one| one.name.clone())
    });
    let where_at = match &landed {
        Some(name) => format!("in {name}"),
        None => "in the inbox".to_string(),
    };
    let mut kept = told_of(&title, &id.to_string(), landed.as_deref());
    kept.insert("id".into(), json!(id.to_string()));
    kept.insert("title".into(), json!(title));
    if let Some(landed) = &landed {
        kept.insert("list".into(), json!(landed));
    }
    kept.insert("proposed".into(), json!(true));
    if planned > 0 {
        kept.insert("steps".into(), json!(planned));
    }
    if !parted.is_empty() {
        kept.insert("parts".into(), json!(parted));
    }
    let mut parts_said = match &gone {
        Some(day) => {
            kept.insert("overdue".into(), json!(true));
            format!(" Its deadline, {day}, has already gone, so it reads as overdue.")
        }
        None => String::new(),
    };
    parts_said.push_str(&match parted.len() {
        0 => String::new(),
        n => format!(
            " It holds {n} part(s), each a task of its own: `workspace_read` it to see them."
        ),
    });
    parts_said.push_str(&parts_gone);
    parts_said.push_str(&referred.said);
    if !referred.set.is_empty() {
        kept.insert("references_set".into(), json!(referred.set));
    }
    if landed.is_none() && whole.is_none() {
        parts_said.push_str(&placing::loose_task(&state, &title));
    }
    if let Some(moved) = from_idea {
        parts_said.push_str(&moved.said);
        if moved.off {
            kept.insert("from_idea".into(), json!(moved.said.trim()));
        }
    }
    for (part, moved) in &parts_from_ideas {
        parts_said.push_str(&format!(" For its part {part:?}:{}", moved.said));
    }
    let parts_off = parts_from_ideas.iter().filter(|(_, one)| one.off).count();
    if parts_off > 0 {
        kept.insert("parts_from_ideas".into(), json!(parts_off));
    }
    kept.insert(
        "for".into(),
        json!(if for_person { "person" } else { "agent" }),
    );
    if for_person {
        return Ok(told(
            format!(
                "Created the task {title:?} {where_at} for the person{}{}: it waits among theirs, \
                 and a `task_edit_steps` (`action: \"tick\"`) of yours on it only gives your \
                 word.{parts_said} [{id}]",
                match tagged.is_empty() {
                    true => String::new(),
                    false => format!(", tagged {tagged}"),
                },
                match planned {
                    0 => String::new(),
                    n => format!(", with {n} step(s)"),
                }
            ),
            Value::Object(kept),
        ));
    }
    Ok(told(
        match planned {
            0 => format!(
                "Created the task {title:?} {where_at}, tagged {tagged}.{parts_said} [{id}]"
            ),
            n => format!(
                "Created the task {title:?} {where_at}, tagged {tagged}, with {n} step(s): \
                 tick each with `task_edit_steps` as you do it, add a round still planned as steps, \
                 and `task_resolve` (`outcome: \"done\"`) once the whole task is done.{parts_said} [{id}]"
            ),
        },
        Value::Object(kept),
    ))
}

fn referred_with_parts(
    id: TaskId,
    referred: Items,
    args: &Value,
    parts: &[Drafted],
) -> Result<Vec<(TaskId, Items)>, Refused> {
    let mut asked = vec![(id, referred)];
    let said = args["parts"].as_array().into_iter().flatten();
    for (part, said) in parts.iter().zip(said) {
        asked.push((part.id, Items::on_a_new_one(said)?));
    }
    Ok(asked)
}

fn already_from_source(task: &Task) -> Value {
    let (said, kept) = match task.completed_at.filter(|_| !task.is_open()) {
        Some(at) => (
            format!(
                "Already a task from that source, and closed on {}: {:?}. {}. If the \
                 person wants it done again, propose it once more with `again` set, saying \
                 in the description how this one ended. Nothing was written.",
                when(at),
                task.title,
                how_it_ended(task)
            ),
            json!({ "id": task.id.to_string(), "title": task.title, "proposed": false, "closed": when(at) }),
        ),
        None => match &task.resolved {
            Some(word) => (
                format!(
                    "Already a task from that source: {:?}, already said {} on {} and \
                     waiting for the person. Nothing was written: {SAID_DONE_WAY_OUT}.",
                    task.title,
                    marked_as(word),
                    when(word.at)
                ),
                json!({
                    "id": task.id.to_string(),
                    "title": task.title,
                    "proposed": false,
                    "said_as": marked_as(word),
                    "said_on": when(word.at),
                }),
            ),
            None => (
                format!(
                    "Already a task from that source: {:?}. Nothing was written.",
                    task.title
                ),
                json!({ "id": task.id.to_string(), "title": task.title, "proposed": false }),
            ),
        },
    };
    told(said, kept)
}

pub(in crate::mcp) fn standing(held: &State, source: &str, again: bool) -> Option<TaskId> {
    already(held, source).filter(|id| {
        held.is_erased(*id) && !again
            || held
                .tasks
                .get(id)
                .is_some_and(|task| task.is_open() || !again)
    })
}

pub(super) const SUGGESTED_LABEL_WORDS: usize = 2;
