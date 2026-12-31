use std::collections::HashSet;

use jiff::civil::{Date, DateTime};
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::api::sharing::secrets_out::all_cut;
use tisty_core::api::syncing::agents;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::api::tasks::references::{lets_out, repo_out};
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::model::RefKind;
use tisty_core::model::{DateSpec, Folder, FolderId, Kept, ListId, Priority};
use tisty_core::{State, Status, Task};
use tisty_plugin::bridge::{Kind, PRIVATE, Seen, Target, holds, reaches, reaches_root};
use tisty_plugin::calls::Fault;
use tisty_plugin::calls::docs::FolderCard;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::calls::docs::FolderOf;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::calls::tasks::TaskReference;
use tisty_plugin::calls::tasks::{self, ListCard, Owner, TaskCard, TaskStatus, TasksList};
use tisty_plugin::manifest::Root;
use tisty_plugin::record::Installed;

use super::Listed;
use crate::plugins::door::reach::{doc_judged, doc_reached, task_reached};
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::found::folders_up;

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

/// The same, each with whether the person has the plugin show it, and whose computer one of assistants is for.
#[cfg(tisty_flag = "plugin_api_next")]
pub fn folders_given(
    state: &State,
    record: &Installed,
    given: &crate::plugins::kept::folders::Given<'_>,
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

pub fn tag_reached(state: &State, record: &Installed, tag: &str) -> bool {
    let wears = |tags: &[tisty_core::Tag]| tags.iter().any(|one| one.as_str() == tag);
    let on_a_task = |task: &Task| wears(&task.tags) && task_reached(record, task);
    let on_a_doc = |kept: &Kept| {
        wears(&kept.tags)
            && state.doc_in_sight(kept)
            && match state.of_a_task(kept) {
                Some(task) => page_reached(state, record, kept, task),
                None => doc_reached(state, record, kept),
            }
    };
    state.tasks.values().any(on_a_task) || state.docs.values().any(on_a_doc)
}

pub fn page_reached(
    state: &State,
    record: &Installed,
    kept: &Kept,
    task: tisty_core::TaskId,
) -> bool {
    state
        .tasks
        .get(&task)
        .is_some_and(|task| task_reached(record, task))
        && doc_judged(state, record, kept, "docs.read", state.shut(kept.id))
}

#[cfg(test)]
#[path = "plugin_bridge_cards_test.rs"]
mod tests;
