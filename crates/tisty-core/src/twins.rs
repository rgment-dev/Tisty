//! The same task, made by the same plugin from the same page on two of a person's computers before
//! they met. Nothing is written or let go: it is worked out as the history is read, so every
//! computer tells the same, and the copy nobody touched is shown inside the other.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ulid::Ulid;

use crate::event::{Event, Op, TaskAdd};
use crate::model::{DateSpec, Kept, StepId, TaskId};
use crate::{State, Task, agent, sourced};

/// How a plugin made a task from a page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Made {
    /// The plugin and the page, shared by every copy.
    from: String,
    /// What it said when it was made, whatever it says now.
    said: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    batch: Option<Ulid>,
    /// Somebody wrote on it since, so it stands on its own for good.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    touched: bool,
}

impl Made {
    fn by_a_plugin(event: &Event, d: &TaskAdd) -> Option<Self> {
        let via = event
            .via
            .as_deref()
            .filter(|via| agent::from_a_plugin(via))?;
        let page = d.source.as_deref().and_then(sourced::page)?;
        Some(Self {
            from: format!("{via}\n{}", sourced::one(&page)),
            said: born_saying(d),
            batch: event.batch,
            touched: false,
        })
    }

    fn born_with(&self, event: &Event) -> bool {
        self.batch.is_some() && self.batch == event.batch
    }
}

// The zone is left out: a day is the same day on a computer that travels. So are its place among the others and how
// the page was spelled.
fn born_saying(d: &TaskAdd) -> String {
    let day = |one: &Option<DateSpec>| one.as_ref().map(|one| (one.at, one.has_time));
    let days: Vec<_> = d
        .reminders
        .iter()
        .map(|one| (one.at, one.has_time))
        .collect();
    digest(&format!(
        "{:?}",
        (
            &d.title,
            day(&d.date),
            day(&d.deadline),
            days,
            &d.priority,
            &d.list,
            &d.tags,
            &d.repeat,
            &d.after,
            &d.part_of,
            d.for_person,
        )
    ))
}

fn digest(said: &str) -> String {
    Sha256::digest(said.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Every task an event writes on or hangs something from, besides those it only mentions in words.
fn named(event: &Event) -> impl Iterator<Item = TaskId> {
    let beside = match &event.op {
        Op::TaskAdd { d, .. } => [d.part_of, d.after],
        Op::TaskMove { d, .. } => [d.part_of.flatten(), None],
        Op::DocAdd { d, .. } => {
            let with = d.said.as_ref().and_then(|said| said.with_task);
            [d.task_of, with.flatten()]
        }
        Op::DocSaid { d, .. } => [d.with_task.flatten(), None],
        Op::RelayPass { task, .. } | Op::RelayShow { task } => [Some(*task), None],
        _ => [None, None],
    };
    event
        .entity_id()
        .into_iter()
        .chain(beside.into_iter().flatten())
}

/// Closing, putting away and the way back say how a task stands and write nothing of anybody's own on it.
fn only_stands(op: &Op) -> bool {
    matches!(
        op,
        Op::TaskDone { .. }
            | Op::TaskDrop { .. }
            | Op::TaskReopen { .. }
            | Op::TaskHide { .. }
            | Op::TaskShow { .. }
    )
}

impl State {
    pub(crate) fn made_by_a_plugin(&self, event: &Event, id: TaskId, d: &TaskAdd) -> Option<Made> {
        let again = self
            .tasks
            .get(&id)
            .is_some_and(|task| task.made.as_ref().is_some_and(|made| made.touched));
        Made::by_a_plugin(event, d).map(|made| Made {
            touched: again || self.awaited(id),
            ..made
        })
    }

    // A computer whose clock runs behind dates what it writes on a task before the task itself.
    fn awaited(&self, id: TaskId) -> bool {
        let papers = |one: &Kept| one.task_of == Some(id) || one.with_task == Some(id);
        self.docs.values().any(papers) || self.tasks.values().any(|one| one.after == Some(id))
    }

    /// Every row an event writes on, also the task whose step it gives a page.
    pub(crate) fn written_on_by(&self, event: &Event) -> Vec<TaskId> {
        let step = match &event.op {
            Op::DocAdd { d, .. } => d.step_of,
            _ => None,
        };
        let holds = |step: StepId| {
            let held = |id: &&TaskId| {
                self.tasks
                    .get(id)
                    .is_some_and(|one| one.step(step).is_some())
            };
            self.twins.values().flatten().find(held).copied()
        };
        // The first document of a folder Tisty made says whose it is, so its row is written too.
        let filled = match &event.op {
            Op::DocAdd { d, .. } => d.folder,
            _ => None,
        };
        let whose = |id: &TaskId| self.folders.get(id).is_some_and(|one| one.made.is_some());
        named(event)
            .chain(step.and_then(holds))
            .chain(filled.filter(whose))
            .collect()
    }

    /// What the copies of a task about to be erased share.
    pub(crate) fn leaving_its_copies(&self, event: &Event) -> Option<String> {
        let Op::TaskDelete { id } = &event.op else {
            return None;
        };
        Some(self.tasks.get(id)?.made.as_ref()?.from.clone())
    }

    /// Whether what was just let in leaves a copy on its own, or brings two together.
    pub(crate) fn twinned(&mut self, event: &Event, leaving: Option<String>) {
        let mut moved = BTreeSet::from_iter(leaving);
        let by_a_plugin = |id: &TaskId| self.tasks.get(id).is_some_and(|one| one.made.is_some());
        let paged = matches!(&event.op, Op::StepAdd { id, d }
            if by_a_plugin(id) && self.docs.values().any(|one| one.step_of == Some(d.step)));
        for id in self.written_on_by(event) {
            if !self.landed_on(event, id) {
                continue;
            }
            let birth = matches!(&event.op, Op::TaskAdd { id: born, .. } if *born == id);
            let Some(made) = self.tasks.get_mut(&id).and_then(|task| task.made.as_mut()) else {
                continue;
            };
            match &event.op {
                op if birth || only_stands(op) => {}
                Op::StepAdd { d, .. } if made.born_with(event) => {
                    made.said = digest(&format!("{}\n{}", made.said, d.text));
                    made.touched |= paged;
                }
                _ => made.touched = true,
            }
            self.twins.entry(made.from.clone()).or_default().insert(id);
            moved.insert(made.from.clone());
        }
        for from in moved {
            self.paired(&from);
        }
    }

    // A part refused where it was to hang wrote nothing on the task it named.
    fn landed_on(&self, event: &Event, id: TaskId) -> bool {
        let (part, whole) = match &event.op {
            Op::TaskAdd { id: part, d } => (part, d.part_of),
            Op::TaskMove { id: part, d } => (part, d.part_of.flatten()),
            _ => return true,
        };
        whole != Some(id)
            || self
                .tasks
                .get(part)
                .is_some_and(|part| part.part_of == whole)
    }

    /// What is done to a task, done to the copies shown inside it too: whoever does it sees one task.
    pub(crate) fn along(&self, id: TaskId, op: impl Fn(TaskId) -> Op) -> Vec<Op> {
        let inside = |one: &TaskId| {
            self.tasks
                .get(one)
                .is_some_and(|one| one.twin_of == Some(id))
        };
        self.twins_of(id)
            .into_iter()
            .filter(inside)
            .map(op)
            .collect()
    }

    pub fn dropping(&self, id: TaskId) -> Vec<Op> {
        let mut ops = vec![Op::TaskDrop { id }];
        ops.extend(self.along(id, |id| Op::TaskDrop { id }));
        ops
    }

    pub fn putting_away(&self, id: TaskId, away: bool) -> Vec<Op> {
        let op = |id| match away {
            true => Op::TaskHide { id },
            false => Op::TaskShow { id },
        };
        let mut ops = vec![op(id)];
        ops.extend(self.along(id, op));
        ops
    }

    /// The copies shown inside this task, or the one it is shown inside of.
    pub fn twins_of(&self, id: TaskId) -> Vec<TaskId> {
        let Some(task) = self.tasks.get(&id) else {
            return Vec::new();
        };
        if let Some(twin) = task.twin_of {
            return vec![twin];
        }
        let from = task.made.as_ref().map(|made| &made.from);
        from.and_then(|from| self.twins.get(from))
            .into_iter()
            .flatten()
            .filter(|one| {
                self.tasks
                    .get(one)
                    .is_some_and(|one| one.twin_of == Some(id))
            })
            .copied()
            .collect()
    }

    /// Each task made on two computers with its copies, and each copy with the one it is shown inside of.
    pub fn made_twice(&self) -> BTreeMap<TaskId, Vec<TaskId>> {
        let shown = |id: &TaskId| self.tasks.get(id).and_then(|one| one.twin_of);
        let copies = self.copies();
        let both: BTreeSet<TaskId> = copies
            .iter()
            .filter_map(shown)
            .chain(copies.iter().copied())
            .collect();
        both.into_iter()
            .map(|id| (id, self.twins_of(id)))
            .filter(|(_, twins)| !twins.is_empty())
            .collect()
    }

    /// Every task shown inside another.
    pub fn copies(&self) -> HashSet<TaskId> {
        let inside = |id: &&TaskId| self.tasks.get(id).is_some_and(|one| one.twin_of.is_some());
        self.twins
            .values()
            .flatten()
            .filter(inside)
            .copied()
            .collect()
    }

    /// Worked out again for a state read back from the cache, which keeps how each was made.
    pub(crate) fn pair_all(&mut self) {
        self.twins.clear();
        for task in self.tasks.values() {
            if let Some(made) = &task.made {
                self.twins
                    .entry(made.from.clone())
                    .or_default()
                    .insert(task.id);
            }
        }
        let all: Vec<String> = self.twins.keys().cloned().collect();
        for from in all {
            self.paired(&from);
        }
    }

    fn paired(&mut self, from: &str) {
        let Some(copies) = self.twins.get_mut(from) else {
            return;
        };
        copies.retain(|id| self.tasks.contains_key(id));
        if copies.is_empty() {
            self.twins.remove(from);
            return;
        }
        let found: Vec<(TaskId, Option<TaskId>)> = copies
            .iter()
            .map(|id| {
                (
                    *id,
                    inside(&self.tasks[id], copies.iter().map(|one| &self.tasks[one])),
                )
            })
            .collect();
        for (id, twin) in found {
            if let Some(task) = self.tasks.get_mut(&id) {
                task.twin_of = twin;
            }
        }
    }
}

/// The copy `task` is shown inside of: the one somebody wrote on, or else the first by its id. That one stands for
/// all of them, so none is inside a copy that is itself inside another. Only one that stands as it does: an open task
/// is never inside a closed one, whoever closed it.
fn inside<'a>(task: &Task, copies: impl Iterator<Item = &'a Task>) -> Option<TaskId> {
    let how = |one: &Task| (one.status, one.hidden);
    let mine = task.made.as_ref().filter(|made| !made.touched)?;
    let (shown, _) = copies
        .filter_map(|one| Some((one, one.made.as_ref()?)))
        .filter(|(one, made)| made.said == mine.said && how(one) == how(task))
        .min_by_key(|(one, made)| (!made.touched, one.id))?;
    (shown.created_by != task.created_by).then_some(shown.id)
}

#[cfg(test)]
#[path = "twins_test.rs"]
mod tests;
