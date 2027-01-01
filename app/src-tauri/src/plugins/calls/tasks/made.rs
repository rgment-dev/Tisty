use serde_json::Value;
use tisty_core::api::tasks::sourced;
use tisty_core::event::{LogAdd, StepAdd, TaskAdd};
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::model::Tag;
use tisty_core::{DeviceId, Op, State, TaskId};
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::tasks::{LONGEST_STEP, TasksAddNote, TasksCreate};
use tisty_plugin::calls::{Fault, Line};
use ulid::Ulid;

use crate::plugin_bridge::Refused;
use crate::plugins::Pass;
use crate::plugins::asking::tasks::{Planned, let_in, list_for, spec, task_of};
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::asking::tasks::{may_ring, rings};
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::cards::priority_of;

pub(crate) fn steps_of(
    task: TaskId,
    texts: impl IntoIterator<Item = Line<LONGEST_STEP>>,
) -> Vec<Op> {
    let mut order = tisty_core::order::first();
    texts
        .into_iter()
        .map(|text| {
            let op = Op::StepAdd {
                id: task,
                d: StepAdd {
                    step: Ulid::generate(),
                    text: text.into_string(),
                    order: order.clone(),
                },
            };
            order = tisty_core::order::after(&order);
            op
        })
        .collect()
}

pub(crate) fn created(state: &State, pass: &Pass, args: &Value) -> Result<Planned, Fault> {
    let TasksCreate {
        title,
        list,
        steps,
        day,
        deadline,
        source,
        #[cfg(tisty_flag = "plugin_api_next")]
        priority,
        #[cfg(tisty_flag = "plugin_api_next")]
        tags,
        #[cfg(tisty_flag = "plugin_api_next")]
        reminders,
    } = tisty_plugin::calls::read(args)?;
    let list = list_for(state, pass, list.0)?;
    let from = source
        .0
        .map(|one| sourced::page(one.as_str()).ok_or_else(|| Fault::invalid("source")))
        .transpose()?;
    #[cfg(tisty_flag = "plugin_api_next")]
    let reminders = rings(reminders.0.into_iter().flatten())?;
    #[cfg(tisty_flag = "plugin_api_next")]
    if !reminders.is_empty() {
        may_ring(pass)?;
    }
    let task = Ulid::generate();
    let mut ops = vec![Op::TaskAdd {
        id: task,
        d: TaskAdd {
            list,
            date: day.0.map(spec),
            deadline: deadline.0.map(spec),
            // A plugin is no assistant: what it adds is for whoever uses it, as if they had written it down.
            for_person: true,
            source: from.clone(),
            #[cfg(tisty_flag = "plugin_api_next")]
            priority: priority.0.map(priority_of),
            #[cfg(tisty_flag = "plugin_api_next")]
            tags: worn(tags.0)?,
            #[cfg(tisty_flag = "plugin_api_next")]
            reminders,
            ..TaskAdd::new(title.as_str(), state.next_task_order())
        },
    }];
    ops.extend(steps_of(task, steps));
    Ok(Planned {
        from,
        ..Planned::on(task, ops)
    })
}

#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn worn<const N: usize>(
    said: Option<impl IntoIterator<Item = Line<N>>>,
) -> Result<Vec<Tag>, Fault> {
    let mut tags = Vec::new();
    for one in said.into_iter().flatten() {
        let tag = Tag::written(one.as_str()).map_err(|_| Fault::invalid("tags"))?;
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    Ok(tags)
}

pub(crate) fn noted(state: &State, pass: &Pass, args: &Value) -> Result<Planned, Fault> {
    let TasksAddNote { task, text } = tisty_plugin::calls::read(args)?;
    let task = task_of(state, pass, task)?;
    let note = Ulid::generate();
    let ops = vec![Op::TaskLog {
        id: task.id,
        d: LogAdd::new(note, text.as_str()),
    }];
    Ok(Planned {
        named: note,
        ..Planned::on(task.id, ops)
    })
}

pub(crate) fn planned(
    state: &State,
    pass: &Pass,
    agent: Option<&DeviceId>,
    method: Method,
    args: &Value,
) -> Result<Planned, Fault> {
    let planned = match method {
        Method::TasksCreate => created(state, pass, args)?,
        Method::TasksAddNote => noted(state, pass, args)?,
        _ => return Err(Refused::Unknown.into()),
    };
    let_in(state, pass, agent, planned)
}
