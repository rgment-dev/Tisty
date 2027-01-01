use std::collections::HashSet;
use std::path::Path;
#[cfg(tisty_flag = "plugin_api_next")]
use std::sync::Mutex;

use jiff::civil::{Date, DateTime};
use serde_json::Value;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::Paths;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::api::sharing::secrets_out::all_cut;
use tisty_core::api::syncing::agents;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::api::tasks::references::{lets_out, repo_out};
use tisty_core::api::tasks::task_docs;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::model::RefKind;
use tisty_core::model::{DateSpec, Folder, FolderId, Kept, ListId, Priority};
use tisty_core::{State, Status, Task};
use tisty_plugin::bridge::{Kind, PRIVATE, Seen, Target, holds, reaches, reaches_root};
use tisty_plugin::calls::docs::{DocCard, DocsList, FolderCard, cut};
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::calls::docs::{DocsListFolders, FolderOf};
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::calls::tasks::TaskReference;
use tisty_plugin::calls::tasks::{
    self, ListCard, Owner, StepCard, TaskCard, TaskRead, TaskStatus, TasksGet, TasksList,
};
use tisty_plugin::calls::{Fault, read};
use tisty_plugin::manifest::Root;
use tisty_plugin::record::Installed;

use super::words::{Words, read_whole};
use super::{Listed, Refused};
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugin_next::selected_tasks::Wanted;
use crate::plugins::door::reach::{doc_reached, page_reached, task_reached, task_within};
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::folders::Given;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::found::{folders_up, listed};
#[cfg(tisty_flag = "plugin_api_next")]
use crate::{Session, held};

pub fn task_card(state: &State, record: &Installed, task: &Task) -> TaskCard {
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
            .filter(|up| task_reached(record, up))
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

pub fn priority(one: Priority) -> Option<tasks::Priority> {
    match one {
        Priority::Do => Some(tasks::Priority::Do),
        Priority::Decide => Some(tasks::Priority::Decide),
        Priority::Delegate => Some(tasks::Priority::Delegate),
        Priority::Minor => Some(tasks::Priority::Minor),
        Priority::Unset => None,
    }
}

pub fn when(spec: &DateSpec) -> String {
    if !spec.has_time {
        return spec.date().to_string();
    }
    here(spec).strftime("%Y-%m-%dT%H:%M").to_string()
}

/// When it is by the clock of this computer.
pub fn here(spec: &DateSpec) -> DateTime {
    let here = jiff::tz::TimeZone::system();
    match spec.floating || !spec.has_time {
        true => spec.at,
        false => spec
            .instant(&here)
            .map_or(spec.at, |at| at.to_zoned_datetime(here).datetime()),
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
pub fn rings(task: &Task) -> Vec<String> {
    let mut all: Vec<DateTime> = task.reminders.iter().map(here).collect();
    all.sort_unstable();
    let said = |at: DateTime| at.strftime("%Y-%m-%dT%H:%M").to_string();
    all.into_iter().map(said).collect()
}

#[cfg(tisty_flag = "plugin_api_next")]
const DOC: &str = "tisty:doc/";
#[cfg(tisty_flag = "plugin_api_next")]
const TASK: &str = "tisty:task/";

/// What points at something the plugin does not read is left out, and so is what lives on one computer.
#[cfg(tisty_flag = "plugin_api_next")]
pub fn references(state: &State, record: &Installed, task: &Task) -> Vec<TaskReference> {
    let seen = |id: &str| {
        doc_named(state, id).is_some_and(|kept| match state.of_a_task(kept) {
            Some(of) => page_reached(state, record, kept, of),
            None => doc_reached(state, record, kept),
        })
    };
    let known = |id: &str| {
        let task = id.parse().ok().and_then(|id| state.tasks.get(&id));
        task.is_some_and(|task| task_reached(record, task))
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

/// The tasks a plugin asks for, as far as one answer goes.
pub fn tasks_listed(
    state: &State,
    record: &Installed,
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
        .filter(|task| task_reached(record, task) && standing.holds(task, &zone))
        .filter(|task| list.is_none_or(|asked| task.list == Some(asked)));
    #[cfg(tisty_flag = "plugin_api_next")]
    let found = found.filter(|task| every.holds(state, &|up| task_reached(record, up), task));
    Ok(listed(
        found,
        |task| task.id.to_string(),
        |task| task_card(state, record, task),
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
    record: &Installed,
    args: &Value,
) -> Result<(TaskRead, Option<String>), Fault> {
    let TasksGet { id } = read(args)?;
    let id = id.0;
    let task = state
        .tasks
        .get(&id)
        .filter(|task| task_within(record, task))
        .ok_or(Refused::Missing)?;
    let page = task_docs::of(state, id)
        .filter(|kept| page_reached(state, record, kept, id))
        .map(|kept| kept.file.clone());
    let said = TaskRead {
        card: task_card(state, record, task),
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
        references: references(state, record, task),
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

pub fn doc_card(state: &State, record: &Installed, kept: &Kept) -> DocCard {
    let above = kept.page_of.and_then(|up| state.docs.get(&up));
    let reached = above.filter(|up| doc_reached(state, record, up));
    DocCard {
        id: kept.file.clone(),
        title: kept.title.clone(),
        folder: kept.folder.map(|folder| folder.to_string()),
        page_of: reached.map(|up| up.file.clone()),
        kind: kind(state, record, kept),
        tags: kept.tags.iter().map(ToString::to_string).collect(),
        language: kept.lang.clone(),
        created_at: kept.made.map(|at| at.to_string()),
        changed_at: kept.wrote.map(|at| at.to_string()),
        locked: state.shut(kept.id),
        archived: state.held_away(kept),
        flagged: kept.flagged.is_some(),
    }
}

pub fn docs_listed(
    state: &State,
    record: &Installed,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Listed<DocCard>, Fault> {
    let DocsList { folder, after, .. } = read(args)?;
    let folder = folder.0.map(|one| one.0.to_string());
    let after = after
        .0
        .map(|one| one.as_str().parse().map_err(|_| Fault::invalid("after")))
        .transpose()?;
    let found = state
        .papers()
        .take_while(|_| !stopped())
        .filter(|kept| after.is_none_or(|at| kept.id > at))
        .filter(|kept| doc_reached(state, record, kept))
        .filter(|kept| {
            folder
                .as_ref()
                .is_none_or(|asked| folders_up(state, kept.folder).contains(asked))
        });
    Ok(listed(
        found,
        |kept| kept.id.to_string(),
        |kept| doc_card(state, record, kept),
    ))
}

fn in_diary(state: &State, kept: &Kept) -> bool {
    let book = match kept.page_of {
        Some(up) => state.docs.get(&up),
        None => Some(kept),
    };
    book.is_some_and(|one| one.diary && one.page_of.is_none())
}

pub fn kind(state: &State, record: &Installed, kept: &Kept) -> String {
    let own = || {
        let mark = format!("{}/", record.id);
        let kinds = kept.kinds.iter().flatten();
        kinds
            .into_iter()
            .find(|one| one.starts_with(&mark))
            .cloned()
    };
    match (in_diary(state, kept), kept.brainstorm) {
        (true, _) => "diary".to_owned(),
        (false, true) => "ideas".to_owned(),
        (false, false) => own().unwrap_or_else(|| "doc".to_owned()),
    }
}

pub fn lists(state: &State, record: &Installed) -> Listed<ListCard> {
    let reached = |id: &ListId| {
        let list = id.to_string();
        reaches(record, "tasks.read", Target::Task { list: Some(&list) })
    };
    let mut lists: Vec<_> = state
        .lists
        .values()
        .filter(|one| reached(&one.id))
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

pub fn folders(state: &State, record: &Installed) -> Listed<FolderCard> {
    // With docs.private alone, each card names its folder by its id: these are the names of those.
    let holding: HashSet<FolderId> = match holds(record, PRIVATE) {
        true => state
            .papers()
            .filter(|kept| doc_reached(state, record, kept))
            .filter_map(|kept| kept.folder)
            .collect(),
        false => HashSet::new(),
    };
    let told = |id: FolderId| {
        state.shows_folder(id) && (holding.contains(&id) || folder_reached(state, record, id))
    };
    let mut folders: Vec<&Folder> = state.folders.values().filter(|one| told(one.id)).collect();
    folders.sort_by(|one, other| (&one.order, one.id).cmp(&(&other.order, other.id)));
    let cards = folders.into_iter().map(|one| FolderCard {
        id: one.id.to_string(),
        name: one.name.clone(),
        parent: one.parent.filter(|up| told(*up)).map(|up| up.to_string()),
        icon: one.icon.clone(),
        color: one.color.clone(),
        #[cfg(tisty_flag = "plugin_api_next")]
        shown: false,
        #[cfg(tisty_flag = "plugin_api_next")]
        computer: None,
    });
    Listed::whole(cards.collect())
}

#[cfg(tisty_flag = "plugin_api_next")]
pub fn folders_asked(
    session: &Mutex<Session>,
    (state, paths): (&State, &Paths),
    record: &Installed,
    args: &Value,
) -> Result<Listed<FolderCard>, Fault> {
    let DocsListFolders {} = read(args)?;
    let given = Given::read(state, &paths.private(), &paths.plugins());
    let me = held(session).store.device().clone();
    Ok(folders_given(state, record, &given, &me))
}

/// The same, each with whether the person has the plugin show it, and whose computer one of assistants is for.
#[cfg(tisty_flag = "plugin_api_next")]
pub fn folders_given(
    state: &State,
    record: &Installed,
    given: &Given<'_>,
    me: &tisty_core::DeviceId,
) -> Listed<FolderCard> {
    let mut all = folders(state, record);
    for one in &mut all.items {
        let Some(id) = one
            .id
            .parse()
            .ok()
            .filter(|id| folder_reached(state, record, *id))
        else {
            continue;
        };
        one.shown = given.is_of(id, &record.id);
        one.computer =
            agents::holds_folder(state, id).then(|| match agents::computer_of(state, Some(id)) {
                None => FolderOf::Everyone,
                Some(one) if one == *me => FolderOf::This,
                Some(_) => FolderOf::Other,
            });
    }
    all
}

pub fn folder_reached(state: &State, record: &Installed, id: FolderId) -> bool {
    let up = folders_up(state, Some(id));
    let common = Kind {
        seen: Seen::Visible,
        types: &[],
    };
    let within = Target::Doc {
        folders: &up,
        root: (reaches_root(record, "docs.read") && agents::holds_folder(state, id))
            .then_some(Root::Agents),
        held_back: state.folder_away(id),
        kind: common,
    };
    reaches(record, "docs.read", within)
}

#[cfg(test)]
#[path = "plugin_bridge_cards_test.rs"]
mod tests;
