use serde_json::Value;
use tisty_core::model::{Status, TaskId};
use tisty_core::{Config, Op, Paths, State, Store, Task};
use tisty_plugin::calls::tending::TasksClose;
use tisty_plugin::calls::{Fault, Refused};
use tisty_session::Desk;

use super::undoing::Back;
use super::{TRIES, Tended, Tending, persons_to_answer, refused};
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
            if !may(&now.state, task, reopen) {
                return Err(persons_to_answer());
            }
            self.standing()?;
            if let Some(is) = self.ended(&mut now, id, reopen)? {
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
    fn ended(&self, now: &mut Session, id: TaskId, reopen: bool) -> Result<Option<Task>, Fault> {
        self.signing(now, |now| {
            let mut desk = Judged {
                now,
                may: |held: &State| {
                    self.task(held, id)
                        .is_ok_and(|task| may(held, task, reopen))
                },
                moved: false,
            };
            let at = jiff::ZonedDateTime::now();
            let said = match reopen {
                true => tisty_session::tasks::reopen(&mut desk, id),
                false => tisty_session::tasks::complete(&mut desk, id, &[], None, at, |_, _| ()),
            };
            match desk.moved {
                true => Ok(None),
                false => said.map(Some).map_err(refused),
            }
        })
    }
}

fn may(state: &State, task: &Task, reopen: bool) -> bool {
    match reopen {
        true => opens_again(task),
        false => ends(state, task),
    }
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
