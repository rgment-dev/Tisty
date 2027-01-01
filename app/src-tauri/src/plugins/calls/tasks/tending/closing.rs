use serde_json::Value;
use tisty_core::model::{Status, TaskId};
use tisty_core::{Config, Op, Paths, State, Store, Task};
use tisty_plugin::calls::tending::TasksClose;
use tisty_plugin::calls::{Fault, Refused};
use tisty_session::Desk;

use super::undoing::Back;
use super::{TRIES, Tended, Tending, persons_to_answer, refused, unwritten};
use crate::Session;
use crate::plugins::kept::undo::Did;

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
            crate::plugins::kept::found::caught_up(self.session)?;
            let mut now = crate::held(self.session);
            let task = self.task(&now.state, id)?;
            if task.is_open() == reopen {
                return Ok(Tended::nothing(id));
            }
            let may = match reopen {
                true => opens_again(&now.state, task),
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
            if let Some(back) = written {
                let next = later(&now.state, id).next().map(|next| next.id);
                let did = match reopen {
                    true => Did::TaskReopened,
                    false => Did::TaskClosed,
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
    fn ended(&self, now: &mut Session, id: TaskId) -> Result<Option<Back>, Fault> {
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
                false => said
                    .map(|is| Some(Back::Closed(Box::new(is))))
                    .map_err(refused),
            }
        })
    }

    /// None when it was not written, as with `ended`.
    fn opened(&self, now: &mut Session, id: TaskId) -> Result<Option<Back>, Fault> {
        self.signing(now, |now| {
            tisty_session::tasks::copies_read_again(now).map_err(refused)?;
            let was = now.state.tasks.get(&id).ok_or(Refused::Missing)?.clone();
            let ops = reopening(&now.state, id);
            let again = closed_again(&now.state, id, &ops).ok_or(Refused::Failed)?;
            let planned = ops.clone();
            let written = now
                .commit_unless(ops, |events| {
                    let held = State::replay(events);
                    let may = self
                        .task(&held, id)
                        .is_ok_and(|task| opens_again(&held, task));
                    !may || reopening(&held, id) != planned
                })
                .map_err(unwritten)?;
            Ok(written.then(|| Back::Reopened(Box::new((was, again)))))
        })
    }
}

/// The next turn goes only while it says what closing this one made it say: moved, renamed or given another day since,
/// it is somebody's work and stays.
pub(super) fn reopening(state: &State, id: TaskId) -> Vec<Op> {
    let mut ops = state.reopening(id);
    let goes = |op: &Op| matches!(op, Op::TaskDelete { .. } | Op::DocDelete { .. });
    if ops.iter().any(goes) && !later(state, id).all(|next| as_born(state, id, next)) {
        ops.retain(|op| !goes(op));
    }
    ops
}

/// What closes it as it was before these opened it, with the next turn they took away.
fn closed_again(state: &State, id: TaskId, ops: &[Op]) -> Option<Vec<Op>> {
    let goes = |op: &&Op| matches!(op, Op::TaskDelete { .. } | Op::DocDelete { .. });
    let kept: Vec<Op> = ops.iter().filter(|op| !goes(op)).cloned().collect();
    let mut back = tisty_core::inverse_all(state, &kept)?;
    if ops.iter().any(|op| goes(&op)) {
        back.extend(born(state, id));
    }
    Some(back)
}

/// The next turn as closing this one made it, or nothing when it makes none.
fn born(state: &State, closed: TaskId) -> Vec<Op> {
    let mut open = state.clone();
    let Some(task) = open.tasks.get_mut(&closed) else {
        return Vec::new();
    };
    let Some(at) = task.completed_at else {
        return Vec::new();
    };
    let zone = task.closed_in.as_deref();
    let zone = zone.and_then(|zone| jiff::tz::TimeZone::get(zone).ok());
    let at = at.to_zoned_datetime(zone.unwrap_or_else(jiff::tz::TimeZone::system));
    task.status = Status::Open;
    open.completing(closed, at)
        .into_iter()
        .skip_while(|op| !matches!(op, Op::TaskAdd { .. }))
        .filter(|op| !matches!(op, Op::TaskDone { .. }))
        .collect()
}

fn as_born(state: &State, closed: TaskId, next: &Task) -> bool {
    let ops = born(state, closed);
    let Some(Op::TaskAdd { d: born, .. }) = ops.first() else {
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

/// The turns that already follow this one.
pub(super) fn later(state: &State, id: TaskId) -> impl Iterator<Item = &Task> {
    let follows = move |one: &&Task| one.after == Some(id) && one.status != Status::Dropped;
    state.tasks.values().filter(follows)
}

/// Closing takes an agent at its word on what it said was done, and lets go of the parts still open: both are for the
/// person to say. With a turn already after this one it would make a second, and take the words of that one off the page
/// they share.
pub(super) fn ends(state: &State, task: &Task) -> bool {
    let said = task.steps.iter().any(|one| one.said && !one.done);
    let parts = state
        .parts_of(task.id)
        .any(|part| part.status == Status::Open && part.twin_of.is_none());
    let last = later(state, task.id).next().is_none();
    task.is_open() && task.resolved.is_none() && !said && !parts && last
}

/// An agent that asked to open it waits for the person's answer, and a turn that stays after it is theirs to settle.
fn opens_again(state: &State, task: &Task) -> bool {
    let ops = reopening(state, task.id);
    let goes = |next: &Task| ops.contains(&Op::TaskDelete { id: next.id });
    task.status == Status::Done && task.reopen_asked.is_none() && later(state, task.id).all(goes)
}
