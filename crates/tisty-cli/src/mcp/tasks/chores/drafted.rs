use serde_json::Value;
use tisty_core::State;
use tisty_core::api::tasks::capture::{self, Draft, Rejected};
use tisty_core::event::{Body, Op, StepAdd, TaskPatch};
use tisty_core::model::{Tag, TaskId};
use ulid::Ulid;

use super::planning::steps_fit;
use crate::mcp::kept::asked::{day, in_order, moments, ranked, strings, text};
use crate::mcp::kept::lists;
use crate::mcp::kept::own_task::INBOX_TAG;
use crate::mcp::kept::refused::Refused;
use crate::mcp::tasks::{new_lists, routines};
use tisty_core::order;

pub(in crate::mcp) struct Drafted {
    pub(in crate::mcp) id: TaskId,
    pub(in crate::mcp) title: String,
    pub(in crate::mcp) source: Option<String>,
    pub(in crate::mcp) ops: Vec<Op>,
    pub(in crate::mcp) planned: usize,
    pub(in crate::mcp) for_person: bool,
}

pub(in crate::mcp) const WHOSE: &str = "`for` says whose task it is: \"agent\" when you will do it and \
    check it yourself, \"person\" when only they can — a manual test, a real device, publishing, \
    merging, a decision. A task is yours or the person's, never both: what only they can do goes \
    in their own task.";

pub(in crate::mcp) fn whose(args: &Value) -> Result<Option<bool>, Refused> {
    match args.get("for") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(one)) if one == "agent" => Ok(Some(false)),
        Some(Value::String(one)) if one == "person" => Ok(Some(true)),
        Some(other) => Err(Refused::Tool(format!(
            "`for` is \"agent\" or \"person\", not {other}. {WHOSE} Nothing was written."
        ))),
    }
}

fn filing(state: &State, args: &Value) -> Result<Option<capture::Filing>, Refused> {
    let Some(name) = text(args, "list") else {
        return Ok(None);
    };
    if !new_lists::asked(args)? || new_lists::exists(state, &name) {
        return Ok(Some(capture::Filing::Named(name)));
    }
    new_lists::not_alike(state, &name)?;
    Ok(Some(capture::Filing::Marked(name)))
}

// A part with no list of its own goes in its mother's, as the app files one; a put-away list takes nothing new.
pub(super) fn mothers_list(state: &State, part_of: Option<TaskId>) -> Option<tisty_core::ListId> {
    part_of
        .and_then(|id| state.tasks.get(&id))
        .and_then(|mother| mother.list)
        .filter(|list| state.lists.get(list).is_some_and(|one| !one.archived))
}

/// One task's events, written nowhere yet, so a whole and its parts land in one transaction.
pub(in crate::mcp) fn drafted(
    state: &State,
    args: &Value,
    title: &str,
    part_of: Option<TaskId>,
    for_person: bool,
) -> Result<Drafted, Refused> {
    steps_fit(&strings(args, "steps")?)?;
    let on = day(args, "date")?;
    let owed = day(args, "deadline")?;
    in_order(on.as_ref(), owed.as_ref())?;

    let mut tags: Vec<Tag> = Vec::new();
    for one in strings(args, "tags")?
        .iter()
        .filter_map(|said| Tag::written(said).ok())
    {
        if !tags.contains(&one) {
            tags.push(one);
        }
    }
    if let Ok(mine) = Tag::new(INBOX_TAG)
        && !tags.contains(&mine)
    {
        tags.push(mine);
    }

    let repeat = routines::repeat_asked(
        args,
        part_of.is_some(),
        on.as_ref().map(tisty_core::DateSpec::date),
    )?;
    let draft = Draft {
        title: title.to_string(),
        date: on,
        deadline: owed,
        priority: ranked(args)?,
        filing: match filing(state, args)? {
            None => mothers_list(state, part_of).map(capture::Filing::Kept),
            said => said,
        },
        tags,
        repeat,
        source: text(args, "source"),
    };
    let plan = capture::plan(state, draft).map_err(|e| with_the_names(refused(e), state))?;
    let id = plan.task;
    let mut ops = plan.ops;
    if let Some(body) = text(args, "description") {
        ops.push(Op::TaskDescribe {
            id,
            d: Body { body: Some(body) },
        });
    }
    let bells = moments(args, "remind")?;
    if !bells.is_empty() {
        ops.push(Op::TaskUpdate {
            id,
            d: TaskPatch {
                reminders: Some(bells),
                ..Default::default()
            },
        });
    }
    let mut step = order::first();
    let mut planned = 0;
    for one in strings(args, "steps")? {
        planned += 1;
        ops.push(Op::StepAdd {
            id,
            d: StepAdd {
                step: Ulid::generate(),
                text: one,
                order: step.clone(),
            },
        });
        step = order::after(&step);
    }
    for op in &mut ops {
        if let Op::TaskAdd { id: born, d } = op
            && *born == id
        {
            d.part_of = part_of;
            d.for_person = for_person;
        }
    }
    Ok(Drafted {
        id,
        title: title.to_string(),
        source: text(args, "source"),
        ops,
        planned,
        for_person,
    })
}

/// A refusal that sends the agent to another call for a handful of names costs it a whole turn.
fn with_the_names(said: Refused, state: &State) -> Refused {
    let Refused::Tool(said) = said else {
        return said;
    };
    if !said.contains("list") {
        return Refused::Tool(said);
    }
    let all = lists::names(state);
    Refused::Tool(match all.is_empty() {
        true => format!("{said} There are no lists at all yet."),
        false => format!("{said} These exist: {}.", all.join(", ")),
    })
}

fn refused(e: Rejected) -> Refused {
    match e {
        Rejected::Untitled => Refused::Tool("a task needs a title.".into()),
        Rejected::NoSuchList(said) => Refused::Tool(format!(
            "there is no list called {said:?}. If the person asked for a new list by that name, \
             send `new_list: true` with it; else leave `list` out and it lands in the inbox."
        )),
        Rejected::AmbiguousList(said) => Refused::Tool(format!(
            "{said:?} matches more than one list. Send the whole name."
        )),

        Rejected::ArchivedList(said) => Refused::Tool(format!(
            "the list {said:?} is put away, so nothing new goes in it. Leave `list` out and it \
             lands in the inbox."
        )),
        other => Refused::Protocol(-32603, format!("{other:?}")),
    }
}
