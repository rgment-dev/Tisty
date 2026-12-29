use serde_json::Value;
use tisty_core::model::{Status, TaskId};
use tisty_core::{Config, Op, Paths, State, Store, Task};
use tisty_plugin::calls::tending::TasksClose;
use tisty_plugin::calls::{Fault, Refused};
use tisty_session::Desk;

use super::undoing::Back;
use super::{TRIES, Tended, Tending, persons_to_answer, refused, unwritten};
use crate::Session;
use crate::plugin_undo::Did;

/// The session as a closing writes on it, where nothing is written on a task that stopped being one it may close.
struct Judged<'a, F> {
    now: &'a mut Session,
    may: F,
    moved: bool,
}

impl<F: Fn(&State) -> bool> Desk for Judged<'_, F> {
    fn paths(&self) -> &Paths {
        &self.now.paths
    }

    fn state(&self) -> &State {
        &self.now.state
    }

    fn config(&self) -> &Config {
        &self.now.config
    }

    fn page_and_store(&mut self) -> (&Paths, &mut Store, &State) {
        self.now.page_and_store()
    }

    fn reload(&mut self) -> tisty_core::Result<bool> {
        self.now.reload()
    }

    fn commit(&mut self, op: Op) -> tisty_core::Result<()> {
        self.commit_all(vec![op])
    }

    fn commit_all(&mut self, ops: Vec<Op>) -> tisty_core::Result<()> {
        let may = &self.may;
        let written = self
            .now
            .commit_unless(ops, |events| !may(&State::replay(events)))?;
        self.moved = !written;
        match written {
            true => Ok(()),
            false => Err(tisty_core::Error::AlreadyRunning),
        }
    }

    fn page_settled(&mut self, task: TaskId) {
        self.now.page_settled(task);
    }
}

impl Tending<'_> {
    pub(super) fn closed(&self, args: &Value) -> Result<Tended, Fault> {
        let asked: TasksClose = tisty_plugin::calls::read(args)?;
        let (id, reopen) = (asked.id.0, asked.reopen.0 == Some(true));
        self.paced()?;
        for _ in 0..TRIES {
            crate::plugin_bridge::caught_up(self.session)?;
            let mut now = crate::held(self.session);
            let task = self.task(&now.state, id)?;
            if task.is_open() == reopen {
                return Ok(Tended::nothing(id));
            }
            let may = match reopen {
                true => opens_again(task),
                false => ends(&now.state, task),
            };
            if !may {
                return Err(persons_to_answer());
            }
            self.standing()?;
            let written = match reopen {
                true => self.opened(&mut now, id)?,
                false => self.ended(&mut now, id)?,
            };
            if let Some(is) = written {
                let next = next_turn(&now.state, id).filter(|_| !reopen);
                let (did, back) = match reopen {
                    true => (Did::TaskReopened, Back::Reopened(Box::new(is))),
                    false => (Did::TaskClosed, Back::Closed(Box::new(is))),
                };
                return Ok(Tended {
                    things: std::iter::once(id).chain(next).collect(),
                    told: Some((did, back)),
                });
            }
            now.fell_behind();
        }
        Err(Refused::Busy.into())
    }

    /// None when it was not written: the task stopped being as it was judged before the store was held.
    fn ended(&self, now: &mut Session, id: TaskId) -> Result<Option<Task>, Fault> {
        self.signing(now, |now| {
            let mut desk = Judged {
                now,
                may: |held: &State| self.task(held, id).is_ok_and(|task| ends(held, task)),
                moved: false,
            };
            let at = jiff::ZonedDateTime::now();
            let said = tisty_session::tasks::complete(&mut desk, id, &[], None, at, |_, _| ());
            match desk.moved {
                true => Ok(None),
                false => said.map(Some).map_err(refused),
            }
        })
    }

    /// None when it was not written, as with `ended`.
    fn opened(&self, now: &mut Session, id: TaskId) -> Result<Option<Task>, Fault> {
        self.signing(now, |now| {
            tisty_session::tasks::copies_read_again(now).map_err(refused)?;
            let ops = reopening(&now.state, id);
            let planned = ops.clone();
            let written = now
                .commit_unless(ops, |events| {
                    let held = State::replay(events);
                    let may = self.task(&held, id).is_ok_and(opens_again);
                    !may || reopening(&held, id) != planned
                })
                .map_err(unwritten)?;
            Ok(now.state.tasks.get(&id).filter(|_| written).cloned())
        })
    }
}

/// The next turn goes only while it says what closing this one made it say: moved, renamed or given another day since,
/// it is somebody's work and stays.
pub(super) fn reopening(state: &State, id: TaskId) -> Vec<Op> {
    let mut ops = state.reopening(id);
    let next = next_turn(state, id).and_then(|next| state.tasks.get(&next));
    if next.is_some_and(|next| !as_born(state, id, next)) {
        ops.retain(|op| !matches!(op, Op::TaskDelete { .. } | Op::DocDelete { .. }));
    }
    ops
}

fn as_born(state: &State, closed: TaskId, next: &Task) -> bool {
    let mut open = state.clone();
    let Some(task) = open.tasks.get_mut(&closed) else {
        return false;
    };
    let Some(at) = task.completed_at else {
        return false;
    };
    let zone = task.closed_in.as_deref();
    let zone = zone.and_then(|zone| jiff::tz::TimeZone::get(zone).ok());
    task.status = Status::Open;
    let ops = open.completing(
        closed,
        at.to_zoned_datetime(zone.unwrap_or_else(jiff::tz::TimeZone::system)),
    );
    let Some(born) = ops.iter().find_map(|op| match op {
        Op::TaskAdd { d, .. } => Some(d),
        _ => None,
    }) else {
        return false;
    };
    let described = ops.iter().find_map(|op| match op {
        Op::TaskDescribe { d, .. } => d.body.as_ref(),
        _ => None,
    });
    let steps = ops.iter().filter_map(|op| match op {
        Op::StepAdd { d, .. } => Some(&d.text),
        _ => None,
    });
    next.title == born.title
        && next.list == born.list
        && next.date == born.date
        && next.deadline == born.deadline
        && next.reminders == born.reminders
        && next.repeat == born.repeat
        && next.tags == born.tags
        && next.priority == born.priority.unwrap_or_default()
        && next.description.as_ref() == described
        && next.steps.iter().map(|one| &one.text).eq(steps)
        && !next.hidden
        && next.part_of.is_none()
        && next.handed.is_none()
}

fn next_turn(state: &State, id: TaskId) -> Option<TaskId> {
    let next = |task: &&Task| task.after == Some(id) && task.is_open();
    state.tasks.values().find(next).map(|task| task.id)
}

/// Closing takes an agent at its word on what it said was done, and lets go of the parts still open: both are for the
/// person to say.
pub(super) fn ends(state: &State, task: &Task) -> bool {
    let said = task.steps.iter().any(|one| one.said && !one.done);
    let parts = state
        .parts_of(task.id)
        .any(|part| part.status == Status::Open && part.twin_of.is_none());
    task.is_open() && task.resolved.is_none() && !said && !parts
}

/// An agent that asked to open it waits for the person's answer.
pub(super) fn opens_again(task: &Task) -> bool {
    task.status == Status::Done && task.reopen_asked.is_none()
}
