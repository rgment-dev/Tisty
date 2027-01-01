use std::path::Path;

use jiff::civil::Date;
use serde_json::Value;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::api::sharing::secrets_out::all_cut;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::api::tasks::references::{lets_out, repo_out};
use tisty_core::api::tasks::task_docs;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::model::RefKind;
use tisty_core::{State, Status, Task};
use tisty_plugin::calls::docs::cut;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::calls::tasks::TaskReference;
use tisty_plugin::calls::tasks::{
    ListCard, Owner, StepCard, TaskCard, TaskRead, TaskStatus, TasksGet, TasksList,
};
use tisty_plugin::calls::{Fault, Listed, Refused, read};

use crate::plugins::Pass;
use crate::plugins::asking::words::{Words, read_whole};
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::cards::rings;
use crate::plugins::kept::cards::{priority, when};
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::found::listed;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::selected_tasks::Wanted;

pub fn task_card(state: &State, pass: &Pass, task: &Task) -> TaskCard {
    let above = task.part_of.and_then(|up| state.tasks.get(&up));
    TaskCard {
        id: task.id.to_string(),
        title: task.title.clone(),
        closed: task.status == Status::Done,
        list: task.list.map(|list| list.to_string()),
        day: task.date.as_ref().map(when),
        deadline: task.deadline.as_ref().map(when),
        priority: priority(task.priority),
        tags: task.tags.iter().map(ToString::to_string).collect(),
        part_of: above
            .filter(|up| pass.reads_task(up))
            .map(|up| up.id.to_string()),
        closed_at: task
            .completed_at
            .filter(|_| task.status == Status::Done)
            .map(|at| at.to_string()),
        closed_on: task
            .counted_on(&jiff::tz::TimeZone::system())
            .filter(|_| task.status == Status::Done)
            .map(|day| day.to_string()),
        owner: match state.agents_own(task) {
            true => Owner::Agent,
            false => Owner::Person,
        },
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
const DOC: &str = "tisty:doc/";
#[cfg(tisty_flag = "plugin_api_next")]
const TASK: &str = "tisty:task/";

/// What points at something the plugin does not read is left out, and so is what lives on one computer.
#[cfg(tisty_flag = "plugin_api_next")]
pub fn references(state: &State, pass: &Pass, task: &Task) -> Vec<TaskReference> {
    let seen = |id: &str| {
        doc_named(state, id).is_some_and(|kept| match state.of_a_task(kept) {
            Some(of) => pass.reads_page(state, kept, of),
            None => pass.reads(state, kept),
        })
    };
    let known = |id: &str| {
        let task = id.parse().ok().and_then(|id| state.tasks.get(&id));
        task.is_some_and(|task| pass.reads_task(task))
    };
    let told = task.referred.iter().filter_map(|one| {
        let target = [&one.target, &one.commit, &one.branch];
        let target = target.into_iter().flatten().next().cloned();
        // Judged by where it points, whatever it is called: a file of the person's may be told as a design.
        let named = target.as_deref().unwrap_or_default();
        let target = match (named.strip_prefix(DOC), named.strip_prefix(TASK)) {
            (Some(id), _) => Some(id.to_owned()).filter(|id| seen(id)),
            (_, Some(id)) => Some(id.to_owned()).filter(|id| known(id)),
            _ => {
                let kind = one.kind();
                let here = matches!(kind, RefKind::Session | RefKind::Worktree | RefKind::File);
                // A kind a later version added may live here too.
                if here || kind.name() != one.kind || !lets_out(one) {
                    return None;
                }
                return Some(told_of(one, target));
            }
        };
        target.map(|id| told_of(one, Some(id)))
    });
    told.collect()
}

#[cfg(tisty_flag = "plugin_api_next")]
fn told_of(one: &tisty_core::model::Reference, target: Option<String>) -> TaskReference {
    TaskReference {
        id: one.id.to_string(),
        kind: one.kind.clone(),
        title: one.title.as_deref().map(|said| all_cut(said).text),
        target,
        repo: repo_out(one),
        step: one.step.map(|step| step.to_string()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Standing {
    status: Status,
    from: Option<Date>,
    to: Option<Date>,
}

impl Standing {
    pub fn holds(self, task: &Task, zone: &jiff::tz::TimeZone) -> bool {
        if task.status != self.status {
            return false;
        }
        if self.from.is_none() && self.to.is_none() {
            return true;
        }
        task.counted_on(zone).is_some_and(|day| {
            self.from.is_none_or(|from| from <= day) && self.to.is_none_or(|to| day <= to)
        })
    }
}

pub fn standing(asked: &TasksList) -> Result<Standing, Fault> {
    let status = match asked.status.0.unwrap_or_default() {
        TaskStatus::Open => Status::Open,
        TaskStatus::Closed => Status::Done,
    };
    let from = asked.from.0.map(|day| day.0);
    let to = asked.to.0.map(|day| day.0);
    if status == Status::Open {
        let wrong = [("from", from), ("to", to)];
        if let Some((field, _)) = wrong.into_iter().find(|(_, day)| day.is_some()) {
            return Err(Fault::invalid(field));
        }
    }
    Ok(Standing { status, from, to })
}

/// The tasks a plugin asks for, as far as one answer goes.
pub fn tasks_listed(
    state: &State,
    pass: &Pass,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Listed<TaskCard>, Fault> {
    #[cfg_attr(not(tisty_flag = "plugin_api_next"), expect(unused_mut))]
    let mut asked: TasksList = read(args)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    let every = narrowed(&mut asked)?;
    let standing = standing(&asked)?;
    let zone = jiff::tz::TimeZone::system();
    let after = asked.after.0.map(|after| after.0);
    let list = asked.list.0.map(|list| list.0);
    let found = state
        .tasks
        .values()
        .take_while(|_| !stopped())
        .filter(|task| after.is_none_or(|at| task.id > at))
        .filter(|task| pass.reads_task(task) && standing.holds(task, &zone))
        .filter(|task| list.is_none_or(|asked| task.list == Some(asked)));
    #[cfg(tisty_flag = "plugin_api_next")]
    let found = found.filter(|task| every.holds(state, &|up| pass.reads_task(up), task));
    Ok(listed(
        found,
        |task| task.id.to_string(),
        |task| task_card(state, pass, task),
    ))
}

/// What `every` asks of each task, with the status it may say put where the rest of the call looks for it.
#[cfg(tisty_flag = "plugin_api_next")]
fn narrowed(asked: &mut TasksList) -> Result<Wanted, Fault> {
    let Some(every) = asked.every.0.take() else {
        return Ok(Wanted::default());
    };
    let every = *every;
    if every.status.0.is_some() {
        if asked.status.0.is_some() {
            return Err(Fault::invalid("status"));
        }
        asked.status = every.status;
    }
    Wanted::of(every, "every")
}

/// The task it names, and the file of its page when the plugin reads it.
pub fn task_asked(
    state: &State,
    pass: &Pass,
    args: &Value,
) -> Result<(TaskRead, Option<String>), Fault> {
    let TasksGet { id } = read(args)?;
    let id = id.0;
    let task = state
        .tasks
        .get(&id)
        .filter(|task| pass.names_task(task))
        .ok_or(Refused::Missing)?;
    let page = task_docs::of(state, id)
        .filter(|kept| pass.reads_page(state, kept, id))
        .map(|kept| kept.file.clone());
    let said = TaskRead {
        card: task_card(state, pass, task),
        description: task.description.clone(),
        steps: task
            .steps
            .iter()
            .map(|step| StepCard {
                id: step.id.to_string(),
                text: step.text.clone(),
                done: step.done,
            })
            .collect(),
        page: None,
        #[cfg(tisty_flag = "plugin_api_next")]
        reminders: rings(task),
        #[cfg(tisty_flag = "plugin_api_next")]
        references: references(state, pass, task),
    };
    Ok((said, page))
}

pub fn task_found(
    mut said: TaskRead,
    page: Option<String>,
    docs: &Path,
    words: Option<&Words<'_>>,
) -> TaskRead {
    said.page = page.and_then(|file| read_whole(docs, &file, words).ok().map(cut));
    said
}

pub fn lists(state: &State, pass: &Pass) -> Listed<ListCard> {
    let mut lists: Vec<_> = state
        .lists
        .values()
        .filter(|one| pass.reaches_tasks("tasks.read", Some(one.id)))
        .collect();
    lists.sort_by(|one, other| (&one.order, one.id).cmp(&(&other.order, other.id)));
    let cards = lists.into_iter().map(|one| ListCard {
        id: one.id.to_string(),
        name: one.name.clone(),
        color: one.color.clone(),
        archived: one.archived,
    });
    Listed::whole(cards.collect())
}
