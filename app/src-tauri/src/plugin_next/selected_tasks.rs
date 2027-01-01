use std::collections::BTreeSet;

use tisty_core::model::{DateSpec, ListId, Priority, Tag, TaskId};
use tisty_core::{State, Status, Task};
use tisty_plugin::calls::tasks::{DaySpan, Owner, TaskFilter, TaskStatus};
use tisty_plugin::calls::{Fault, Id};
use tisty_plugin::record::Installed;

use crate::plugin_bridge::cards::here;
use crate::plugins::asking::tasks::priority_of;
use crate::plugins::door::reach::task_reached;

/// What a filter asks of each task. What is left out asks for nothing.
#[derive(Debug, Default)]
pub struct Wanted {
    status: Option<Status>,
    lists: BTreeSet<ListId>,
    tags: Vec<Tag>,
    priorities: Vec<Priority>,
    day: Option<DaySpan>,
    deadline: Option<DaySpan>,
    owner: Option<Owner>,
    part_of: Option<TaskId>,
}

impl Wanted {
    /// `at` names the argument in a refusal.
    pub fn of(asked: TaskFilter, at: &str) -> Result<Self, Fault> {
        // Taken apart whole: one that a plugin asks for and nobody reads would let in more than it said.
        let TaskFilter {
            status,
            lists,
            tags,
            priorities,
            day,
            deadline,
            owner,
            part_of,
        } = asked;
        let tags = tags.0.into_iter().flatten();
        let tags: Result<_, _> = tags.map(|one| Tag::new(one.as_str())).collect();
        let priorities = priorities.0.into_iter().flatten();
        Ok(Self {
            status: status.0.map(|one| match one {
                TaskStatus::Open => Status::Open,
                TaskStatus::Closed => Status::Done,
            }),
            lists: lists.0.into_iter().flatten().map(|Id(id)| id).collect(),
            tags: tags.map_err(|_| Fault::invalid(at))?,
            priorities: priorities.map(priority_of).collect(),
            day: day.0,
            deadline: deadline.0,
            owner: owner.0,
            part_of: part_of.0.map(|one| one.0),
        })
    }

    /// Of a task the plugin already reaches.
    pub fn holds(&self, state: &State, record: &Installed, task: &Task) -> bool {
        // Its card tells no parent out of reach, and nor does this.
        let part = |up: TaskId| {
            task.part_of == Some(up)
                && state
                    .tasks
                    .get(&up)
                    .is_some_and(|up| task_reached(record, up))
        };
        self.status.is_none_or(|asked| task.status == asked)
            && (self.lists.is_empty() || task.list.is_some_and(|one| self.lists.contains(&one)))
            && self.tags.iter().all(|one| task.tags.contains(one))
            && (self.priorities.is_empty() || self.priorities.contains(&task.priority))
            && within(self.day, task.date.as_ref())
            && within(self.deadline, task.deadline.as_ref())
            && self
                .owner
                .is_none_or(|asked| (asked == Owner::Agent) == state.agents_own(task))
            && self.part_of.is_none_or(part)
    }
}

fn within(asked: Option<DaySpan>, day: Option<&DateSpec>) -> bool {
    let Some(DaySpan { from, to }) = asked else {
        return true;
    };
    day.map(|day| here(day).date()).is_some_and(|day| {
        from.0.is_none_or(|from| from.0 <= day) && to.0.is_none_or(|to| day <= to.0)
    })
}
