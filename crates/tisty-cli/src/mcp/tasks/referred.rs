//! References written through `task_update` and `task_create`: several in one call, all or none.

mod changing;
mod meaning;
mod naming;
mod refusing;
mod telling;

use super::reference_items::{Items, Place};
use super::reference_reading::{as_shown, out_of_sight};
use crate::mcp::kept::asked::text;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::naming_tasks::gone;
use crate::mcp::kept::refused::{Refused, moved};
use crate::mcp::kept::store_opened::opened;
use serde_json::Value;
use tisty_core::api::tasks::references::{self, Gathered, Origin, RefId, Refused as Kept};
use tisty_core::model::{RecordId, Task, TaskId};
use tisty_core::{DeviceId, Event, Op, Paths, Pen, State, Store};

enum How {
    Added,
    /// What it said before, when this changed it.
    Updated(Gathered),
    Same,
    StaysOnTheTask,
    Raised(Gathered),
    Recorded(RecordId),
    Retargeted(Gathered),
    Carried(Gathered, TaskId),
    /// It was in the other task already, so only this one's went.
    Joined(Gathered, TaskId),
    Removed(Gathered),
}

struct Done {
    task: TaskId,
    id: RefId,
    how: How,
    /// The kind its address reads as, when the call said another.
    seen: Option<&'static str>,
}

/// References worked out against a state that already holds the ones before them in the call.
pub(in crate::mcp) struct Plan<'a> {
    paths: &'a Paths,
    state: State,
    by: DeviceId,
    here: DeviceId,
    ops: Vec<Op>,
    done: Vec<Done>,
}

/// What `task_update` was asked of its references, checked without writing any of it.
pub(in crate::mcp) fn checked(paths: &Paths, args: &Value, items: &Items) -> Result<(), Refused> {
    let (state, store) = opened(paths)?;
    let id = reached(&state, args)?;
    Plan::on(paths, state, &store)?.all(id, items)
}

pub(in crate::mcp) fn update(paths: &Paths, args: &Value, items: &Items) -> Result<Value, Refused> {
    let (state, mut store) = opened(paths)?;
    let id = reached(&state, args)?;
    let mut plan = Plan::on(paths, state, &store)?;
    plan.all(id, items)?;
    plan.write(&mut store, id)?;
    plan.told(id)
}

// A closed task takes references: they change nothing of how it ended.
fn reached(state: &State, args: &Value) -> Result<TaskId, Refused> {
    let said = text(args, "task").unwrap_or_default();
    super::chores::seen_task(state, &said).map(|(id, _)| id)
}

impl<'a> Plan<'a> {
    pub(in crate::mcp) fn on(
        paths: &'a Paths,
        state: State,
        store: &Store,
    ) -> Result<Self, Refused> {
        let config = tisty_core::Config::load_or_init(paths).map_err(hitch)?;
        Ok(Self {
            paths,
            state,
            by: store.device().clone(),
            here: config.device_id,
            ops: Vec::new(),
            done: Vec::new(),
        })
    }

    /// Takes in what the same batch writes first, such as the task the references go on.
    pub(in crate::mcp) fn after(&mut self, ops: &[Op]) {
        for op in ops {
            let event = Event::new(self.by.clone(), jiff::Timestamp::now(), op.clone());
            self.state.apply(&event);
        }
    }

    pub(in crate::mcp) fn into_ops(self) -> Vec<Op> {
        self.ops
    }

    pub(in crate::mcp) fn all(&mut self, task: TaskId, items: &Items) -> Result<(), Refused> {
        for one in &items.add {
            self.add(task, one)?;
        }
        for one in &items.change {
            self.change(task, one)?;
        }
        for (place, said) in &items.remove {
            self.remove(task, *place, said)?;
        }
        Ok(())
    }

    fn task(&self, id: TaskId) -> Result<&Task, Refused> {
        self.state
            .tasks
            .get(&id)
            .ok_or_else(|| gone(&self.state, &id.to_string()))
    }

    fn keep(&mut self, ops: Vec<Op>) {
        self.after(&ops);
        self.ops.extend(ops);
    }

    fn leads_out_of_sight(&self, one: &Gathered) -> bool {
        one.target
            .as_deref()
            .is_some_and(|at| out_of_sight(&self.state, at))
    }

    // However a hidden task was named, it reads as one that is not there.
    fn within_sight(
        &self,
        id: TaskId,
        place: Place,
        said: &str,
        ops: &[Op],
    ) -> Result<(), Refused> {
        let away = ops.iter().any(|op| match op {
            Op::TaskRef { d, .. } => d
                .target
                .as_deref()
                .is_some_and(|at| out_of_sight(&self.state, at)),
            _ => false,
        });
        match away {
            true => Err(self.refused(id, place, said, Kept::NoTarget)),
            false => Ok(()),
        }
    }

    fn done(&mut self, task: TaskId, id: RefId, how: How) {
        self.done.push(Done {
            task,
            id,
            how,
            seen: None,
        });
    }

    fn standing(&self, task: TaskId, id: RefId) -> Option<Gathered> {
        let mut found = references::gathered(&self.state, None, self.state.tasks.get(&task)?)
            .into_iter()
            .find(|one| one.id == id && one.from == Origin::Reference)?;
        as_shown(&self.state, &mut found);
        Some(found)
    }

    pub(in crate::mcp) fn write(&mut self, store: &mut Store, id: TaskId) -> Result<(), Refused> {
        if self.ops.is_empty() {
            return Ok(());
        }
        let touched: Vec<TaskId> = self
            .done
            .iter()
            .flat_map(|one| {
                let other = match one.how {
                    How::Carried(_, from) | How::Joined(_, from) => Some(from),
                    _ => None,
                };
                std::iter::once(one.task).chain(other)
            })
            .collect();
        let written = store
            .write_unless(std::mem::take(&mut self.ops), move |events| {
                let now = State::replay(events);
                touched
                    .iter()
                    .any(|id| now.tasks.get(id).is_none_or(Task::put_away))
            })
            .map_err(hitch)?;
        match written {
            Some(_) => Ok(()),
            None => Err(moved(self.task(id)?)),
        }
    }
}

/// The references of a task being created, which comes first, and of its parts, in the same batch.
#[derive(Default)]
pub(in crate::mcp) struct OnNew {
    pub(in crate::mcp) ops: Vec<Op>,
    pub(in crate::mcp) said: String,
    pub(in crate::mcp) set: Vec<Value>,
}

pub(in crate::mcp) fn on_new(
    paths: &Paths,
    state: &State,
    store: &Store,
    written: &[Op],
    asked: &[(TaskId, Items)],
) -> Result<OnNew, Refused> {
    let Some((whole, _)) = asked
        .first()
        .filter(|_| asked.iter().any(|(_, one)| !one.is_empty()))
    else {
        return Ok(OnNew::default());
    };
    let mut plan = Plan::on(paths, state.clone(), store)?;
    plan.after(written);
    for (id, items) in asked {
        plan.all(*id, items)?;
    }
    let (said, set) = plan.put_on_new(*whole)?;

    Ok(OnNew {
        ops: plan.into_ops(),
        said,
        set,
    })
}
