use serde_json::{Map, Value, json};
use tisty_core::Paths;

use super::super::joined::linked_writing::spoken;
use super::arguments::{map_without, require_enum};
use crate::mcp::kept::asked::{day, in_order, moments, strings, text};
use crate::mcp::kept::merging::merge_answers;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::told;
use crate::mcp::kept::within_reach::{already_said_done, reaching};
use crate::mcp::tasks::chores::{describe, note, plan, remind, untick};
use crate::mcp::tasks::days::{DAYS, only_theirs, reschedule};
use crate::mcp::tasks::mending::{rename, reword_note, reword_step, unplan};
use crate::mcp::tasks::moving::{hung_under, list_named, move_task};
use crate::mcp::tasks::saying::{say_done, say_not_doing, say_reopen};
use crate::mcp::tasks::{chores, layered_writes, leading, owning, records, step_order, task_state};

pub(super) fn task_update(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let Some(task_id) = text(args, "task") else {
        return Err(Refused::Tool("`task_update` requires `task`.".into()));
    };
    let has_title = args.get("title").is_some();
    let has_desc = args.get("description").is_some();
    let has_dates = args.get("date").is_some() || args.get("deadline").is_some();
    let has_remind = args.get("add_reminders").is_some();
    let has_move = args.get("list").is_some() || args.get("part_of").is_some();
    if args.get("for").is_some() {
        if has_title || has_desc || has_dates || has_remind || has_move {
            return Err(Refused::Tool(
                "`for` goes in a call of its own, with `task` and `body`: the owner changes apart \
                 from the rest."
                    .into(),
            ));
        }
        let mapped = json!({ "task": task_id, "for": args["for"], "body": args["body"] });
        return spoken(paths, "task_update", &mapped, "body", |a| {
            owning::owner(paths, a)
        });
    }
    if !(has_title || has_desc || has_dates || has_remind || has_move) {
        return Err(Refused::Tool(
            "`task_update` needs at least one field to change: `title`, `description`, `date`, \
             `deadline`, `add_reminders`, `list`, or `part_of`."
                .into(),
        ));
    }
    let kept = precheck_task_update(paths, args, &task_id)?;
    let has_dates = has_dates && kept.is_none();
    if let Some((_, said)) = &kept
        && !(has_title || has_desc || has_remind || has_move)
    {
        return Err(Refused::Tool(format!("{said} nothing changed.")));
    }
    let mut answers = Vec::new();
    if has_title {
        let sub = json!({ "task": task_id, "title": args["title"] });
        answers.push(rename(paths, &sub)?);
    }
    if has_desc {
        let sub = json!({ "task": task_id, "body": args["description"] });
        answers.push(spoken(paths, "task_update", &sub, "body", |a| {
            describe(paths, a)
        })?);
    }
    if has_dates {
        let mut sub = Map::new();
        sub.insert("task".into(), json!(task_id));
        if let Some(d) = args.get("date") {
            sub.insert("date".into(), d.clone());
        }
        if let Some(d) = args.get("deadline") {
            sub.insert("deadline".into(), d.clone());
        }
        answers.push(reschedule(paths, &Value::Object(sub))?);
    }
    if has_remind {
        let sub = json!({ "task": task_id, "at": args["add_reminders"] });
        answers.push(remind(paths, &sub)?);
    }
    if has_move {
        let mut sub = Map::new();
        sub.insert("task".into(), json!(task_id));
        if let Some(l) = args.get("list") {
            sub.insert("list".into(), l.clone());
        }
        if let Some(p) = args.get("part_of") {
            sub.insert("part_of".into(), p.clone());
        }
        answers.push(move_task(paths, &Value::Object(sub))?);
    }
    if let Some((theirs, said)) = kept {
        answers.push(told(
            format!("{said} the rest was applied."),
            json!({ "kept_theirs": theirs }),
        ));
    }
    Ok(merge_answers(answers))
}

fn precheck_task_update(
    paths: &Paths,
    args: &Value,
    task_id: &str,
) -> Result<Option<(Vec<&'static str>, String)>, Refused> {
    let has_title = args.get("title").is_some();
    let has_desc = args.get("description").is_some();
    let has_dates = args.get("date").is_some() || args.get("deadline").is_some();
    if has_title && text(args, "title").is_none() {
        return Err(Refused::Tool("renaming needs the new `title`.".into()));
    }
    if has_desc && text(args, "description").is_none() {
        return Err(Refused::Tool(
            "describing needs `description`, in the Tisty language.".into(),
        ));
    }
    let (on, owed) = match has_dates {
        true => (day(args, "date")?, day(args, "deadline")?),
        false => (None, None),
    };
    if args.get("add_reminders").is_some() && moments(args, "add_reminders")?.is_empty() {
        return Err(Refused::Tool(
            "`add_reminders` needs at least one timestamp like 2026-08-31T09:00.".into(),
        ));
    }
    let (state, _) = opened(paths)?;
    let (_, task) = reaching(&state, task_id)?;
    // A mark judges the work, not the person's plan: dates, reminders and priority still move.
    if (has_title || has_desc)
        && let Some(why) = already_said_done(task, "updating it")
    {
        return Err(why);
    }
    let mut kept = None;
    if has_dates && !owning::plans_reach(&state, task) {
        let theirs: Vec<&'static str> = DAYS
            .into_iter()
            .filter(|key| args.get(key).is_some())
            .collect();
        let said = only_theirs(task, &theirs);
        kept = Some((theirs, said));
    } else if has_dates {
        let clears = |key: &str| args.get(key).is_some_and(Value::is_null);
        if on.is_none() && owed.is_none() && !clears("date") && !clears("deadline") {
            return Err(Refused::Tool(
                "moving a day needs a `date` or a `deadline`. Send null to take one off.".into(),
            ));
        }
        let eff_on = match (&on, clears("date")) {
            (Some(v), _) => Some(v.clone()),
            (None, true) => None,
            (None, false) => task.date.clone(),
        };
        let eff_owed = match (&owed, clears("deadline")) {
            (Some(v), _) => Some(v.clone()),
            (None, true) => None,
            (None, false) => task.deadline.clone(),
        };
        in_order(eff_on.as_ref(), eff_owed.as_ref())?;
    }
    if args.get("list").is_some() {
        let Some(name) = text(args, "list") else {
            return Err(Refused::Tool(
                "`list` must be a non-empty list name.".into(),
            ));
        };
        list_named(&state, &name)?;
    }
    if let Some(p) = args.get("part_of")
        && !p.is_null()
    {
        let Ok(up) = text(args, "part_of")
            .unwrap_or_default()
            .parse::<tisty_core::model::TaskId>()
        else {
            return Err(Refused::Tool(
                "`part_of` must be a parent task ID or null to detach.".into(),
            ));
        };
        hung_under(&state, task, up)?;
    }
    Ok(kept)
}

pub(super) fn task_edit_steps(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let action = require_enum(
        args,
        "action",
        &[
            "add",
            "tick",
            "untick",
            "reword",
            "remove",
            "set_state",
            "discard",
            "undiscard",
            "important",
            "unimportant",
            "move",
        ],
    )?;
    if !matches!(action, "add" | "move")
        && (args.get("before").is_some() || args.get("after").is_some())
    {
        return Err(Refused::Tool(
            "`before` and `after` place a step: they go with `action: \"add\"` or \
             `action: \"move\"` alone. Nothing changed."
                .into(),
        ));
    }
    if action != "discard" && args.get("why").is_some() {
        return Err(Refused::Tool(
            "`why` goes with `action: \"discard\"` alone: the reason a step will not be done."
                .into(),
        ));
    }
    let mut clean = map_without(args, &["action"]);
    match action {
        "add" => {
            if clean.get("steps").is_none()
                && let Some(one) = text(args, "step")
            {
                clean.remove("step");
                clean.insert("steps".into(), json!([one]));
            }
            let clean = Value::Object(clean);
            match step_order::plan_beside(paths, &clean)? {
                Some(placed) => Ok(placed),
                None => plan(paths, &clean),
            }
        }
        "move" => step_order::move_step(paths, &Value::Object(clean)),
        "tick" => {
            let mapped = Value::Object(clean);
            spoken(paths, "task_edit_steps", &mapped, "state", |a| {
                task_state::tick(paths, a)
            })
        }
        "set_state" => {
            if text(args, "step").is_some() || !strings(args, "steps")?.is_empty() {
                return Err(Refused::Tool(
                    "`action: \"set_state\"` updates `state` only; use `action: \"tick\"` to tick steps too.".into(),
                ));
            }
            if text(args, "state").is_none() {
                return Err(Refused::Tool(
                    "`action: \"set_state\"` requires `state`.".into(),
                ));
            }
            let mapped = Value::Object(clean);
            spoken(paths, "task_edit_steps", &mapped, "state", |a| {
                task_state::tick(paths, a)
            })
        }
        "untick" => untick(paths, &Value::Object(clean)),
        "reword" => reword_step(paths, &Value::Object(clean)),
        "remove" => unplan(paths, &Value::Object(clean)),
        "discard" => layered_writes::discard(paths, &Value::Object(clean)),
        "undiscard" => layered_writes::undiscard(paths, &Value::Object(clean)),
        "important" => layered_writes::mark(paths, &Value::Object(clean), true),
        "unimportant" => layered_writes::mark(paths, &Value::Object(clean), false),
        _ => unreachable!(),
    }
}

pub(super) fn task_note(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let action = require_enum(args, "action", &["add", "reword"])?;
    if action == "reword"
        && let Some(name) = ["step", "record", "important"]
            .into_iter()
            .find(|one| args.get(*one).is_some())
    {
        return Err(Refused::Tool(format!(
            "`{name}` goes with `action: \"add\"`: a reworded note keeps its step and its mark, \
             and a record moves on with a new note. To mark a note you have, `task_edit_steps` \
             (`action: \"important\"`) takes its id."
        )));
    }
    if args.get("record").is_some() && args.get("important").is_some() {
        return Err(Refused::Tool(
            "`important` goes on a plain note, not with `record`: a record on a step is marked \
             with `task_edit_steps` (`action: \"important\"`) and its `ref`. Nothing was written."
                .into(),
        ));
    }
    let clean = Value::Object(map_without(args, &["action"]));
    let said = match action {
        "add" if args.get("record").is_some() => spoken(paths, "task_note", &clean, "body", |a| {
            records::filed(paths, a)
        }),
        "add" => spoken(paths, "task_note", &clean, "body", |a| note(paths, a)),
        "reword" => spoken(paths, "task_note", &clean, "body", |a| {
            reword_note(paths, a)
        }),
        _ => unreachable!(),
    }?;
    let body = text(args, "body").unwrap_or_default();
    Ok(chores::unpathed_told(said, &body))
}

pub(super) fn task_resolve(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let outcome = require_enum(
        args,
        "outcome",
        &["done", "not_doing", "reopen", "withdraw"],
    )?;
    let clean = Value::Object(map_without(args, &["outcome"]));
    // Taking a word back keeps its `body` as a note, so it is turned like any other.
    if outcome == "withdraw" || (outcome == "reopen" && owning::own_word_open(paths, args)) {
        return spoken(paths, "task_resolve", &clean, "body", |a| {
            owning::withdraw(paths, a)
        });
    }
    if outcome != "reopen" {
        leading::may_resolve(paths, args)?;
    }
    if outcome != "done"
        && ["branch", "pr", "why"]
            .iter()
            .any(|key| text(args, key).is_some())
    {
        return Err(Refused::Tool(
            "`branch`, `pr` and `why` apply only to `outcome: \"done\"`.".into(),
        ));
    }
    match outcome {
        "done" => spoken(paths, "task_resolve", &clean, "body", |a| {
            say_done(paths, a)
        }),
        "not_doing" => spoken(paths, "task_resolve", &clean, "body", |a| {
            say_not_doing(paths, a)
        }),
        "reopen" => spoken(paths, "task_resolve", &clean, "body", |a| {
            say_reopen(paths, a)
        }),
        _ => unreachable!(),
    }
}
