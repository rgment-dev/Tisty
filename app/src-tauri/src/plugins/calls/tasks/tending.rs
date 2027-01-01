use std::sync::Mutex;

use serde_json::Value;
use tauri::Manager;
use tisty_core::event::Whence;
use tisty_core::model::{ListId, TaskId};
use tisty_core::{State, Task};
use tisty_plugin::bridge::{Target, reaches};
use tisty_plugin::calls::things::{Outcome, Settled, Thing};
use tisty_plugin::calls::{Cause, Fault, Id, Refused};
use tisty_plugin::record::Installed;

use crate::plugin_next::Asked;
use crate::plugins::kept::undo::{Did, Done, offer};
use crate::plugins::kept::why;
use crate::{Refusal, Session};

mod changing;
mod closing;
mod undoing;

/// Another program may write in the same moment: it is planned again on what the task says by then.
const TRIES: usize = 5;

/// What was done, and how the person may take it back. A call that found all as it asked for did nothing.
struct Tended {
    things: Vec<TaskId>,
    told: Option<(Did, undoing::Back)>,
}

impl Tended {
    fn nothing(task: TaskId) -> Self {
        Self {
            things: vec![task],
            told: None,
        }
    }

    /// What the person did with a click right before is no news to them.
    fn news(&mut self, pressed: bool) -> Option<(Did, undoing::Back)> {
        self.told.take().filter(|_| !pressed)
    }
}

/// Who asks, and with which permission. It is judged on each task as it stands when it is written.
struct Tending<'a> {
    session: &'a Mutex<Session>,
    record: &'a Installed,
    permission: &'a str,
    stopped: &'a dyn Fn() -> bool,
}

pub(crate) fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    let session = asked.app.state::<Mutex<Session>>();
    let tending = Tending {
        session: &session,
        record: asked.record,
        permission: asked.door.first(),
        stopped: asked.stopped,
    };
    let mut tended = match asked.door.name {
        "tasks.update" => tending.changed(asked.args),
        "tasks.close" => tending.closed(asked.args),
        _ => Err(Refused::Unknown.into()),
    }?;
    if let Some((did, back)) = tended.news(asked.pressed) {
        let done = vec![Done::new(did, back.title())];
        offer(asked.app, &asked.record.id, done, move |app| {
            back.taken(&app.state::<Mutex<Session>>())
        });
    }
    let settled = Settled {
        answer: Outcome::Done,
        things: tended
            .things
            .into_iter()
            .map(|task| Thing::Task { task: Id(task) })
            .collect(),
        print: None,
        review: None,
    };
    Ok(serde_json::to_value(settled).map_err(|_| Refused::Failed)?)
}

impl Tending<'_> {
    fn reached(&self, list: Option<ListId>) -> bool {
        let list = list.map(|one| one.to_string());
        let target = Target::Task {
            list: list.as_deref(),
        };
        reaches(self.record, self.permission, target)
    }

    /// One out of reach is told as one that is not there.
    fn task<'a>(&self, state: &'a State, id: TaskId) -> Result<&'a Task, Refused> {
        state
            .tasks
            .get(&id)
            .filter(|task| !task.put_away() && self.reached(task.list))
            .ok_or(Refused::Missing)
    }

    /// Waits while it asks faster than a person could follow, rather than tell it to come back.
    fn paced(&self) -> Result<(), Fault> {
        loop {
            self.standing()?;
            let wait = crate::held(self.session).tended.pace.turn(&self.record.id);
            match wait {
                Some(wait) => std::thread::sleep(wait),
                None => return Ok(()),
            }
        }
    }

    fn standing(&self) -> Result<(), Fault> {
        match (self.stopped)() {
            true => Err(Refused::Cancelled.into()),
            false => Ok(()),
        }
    }

    /// Signed by the person's computer in the name of the plugin, so it needs no assistant turned on.
    fn signing<T>(&self, now: &mut Session, run: impl FnOnce(&mut Session) -> T) -> T {
        let whence = Whence {
            way: None,
            talks: crate::plugins::kept::talked::converses(self.record),
        };
        now.words_from(whence, |now| now.as_plugin(&self.record.id, run))
    }
}

/// It reads as the person's own yes or no, which no plugin gives.
fn persons_to_answer() -> Fault {
    Refused::For(Cause::Change).into()
}

fn unwritten(error: tisty_core::Error) -> Fault {
    refused(Refusal::from(error))
}

fn refused(why: Refusal) -> Fault {
    match why.code {
        "storeBusy" => why::because(Refused::Busy, why),
        _ => why::told(why),
    }
}

#[cfg(test)]
#[path = "tending_test.rs"]
mod tests;
