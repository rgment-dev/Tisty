use serde_json::Value;
use tisty_core::api::mcp::agent::through_plugin;
use tisty_core::api::tasks::sourced;
use tisty_core::event::{Event, Telling, Whence};
use tisty_core::{DeviceId, Op, Paths, Pen, State, Store, TaskId};
use tisty_plugin::calls::tasks::{NoteWritten, TaskWritten};
use tisty_plugin::calls::{Fault, Id};
use tisty_plugin::record::Installed;
use ulid::Ulid;

use super::{reached, task_of};
use crate::plugin_bridge::Refused;
use crate::plugins::kept::why::{because, told as failed};
use crate::{Refusal, Session};

#[derive(Debug)]
pub(crate) struct Planned {
    pub named: Ulid,
    pub about: TaskId,
    pub ops: Vec<Op>,
    /// The page the task comes from, which makes one alone.
    pub from: Option<String>,
    pub(crate) telling: Telling,
}

impl Planned {
    pub(crate) fn on(task: TaskId, ops: Vec<Op>) -> Self {
        Self {
            named: task,
            about: task,
            ops,
            from: None,
            telling: Telling::None,
        }
    }

    fn said(&self) -> Result<Value, Fault> {
        match self.named == self.about {
            true => said_of(Some(self.about), true),
            false => Ok(serde_json::to_value(NoteWritten {
                id: self.named.to_string(),
            })
            .map_err(|_| Refused::Failed)?),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Written {
    pub said: Value,
    /// The task the person hears of, or none where nothing was written.
    pub told: Option<TaskId>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(crate) struct Told {
    pub plugin: String,
    pub task: String,
}

/// What a page answers that made a task already, of those the plugin reaches: its id, or none where the person let it go.
pub(crate) fn already_there(
    state: &State,
    record: &Installed,
    from: &str,
) -> Option<Result<Written, Fault>> {
    let id = sourced::already_among(
        state,
        from,
        |task| reached(record, task.list),
        reached(record, None),
    )?;
    let reachable = state
        .tasks
        .get(&id)
        .filter(|task| !task.folded() && !task.is_dropped());
    Some(nothing_made(reachable.map(|task| task.id)))
}

pub(crate) fn nothing_made(task: Option<TaskId>) -> Result<Written, Fault> {
    said_of(task, false).map(|said| Written { said, told: None })
}

/// The same with the store held, whose history also tells what the plugin made itself and the person moved away or erased.
pub(crate) fn there_by_now(
    events: &[Event],
    record: &Installed,
    from: &str,
) -> Option<Result<Written, Fault>> {
    already_there(&State::replay(events), record, from).or_else(|| {
        sourced::made_through(events, &through_plugin(&record.id), from).then(|| nothing_made(None))
    })
}

/// Why a note no longer goes on that task, which may have been moved, closed or put away since it was planned.
pub(crate) fn no_note_on(events: &[Event], record: &Installed, task: TaskId) -> Option<Refused> {
    task_of(&State::replay(events), record, Id(task)).err()
}

pub(crate) fn said_of(task: Option<TaskId>, created: bool) -> Result<Value, Fault> {
    let id = task.map(|one| one.to_string());
    Ok(serde_json::to_value(TaskWritten { id, created }).map_err(|_| Refused::Failed)?)
}

// The same door the MCP is held to decides, so a plugin never has more than an assistant. With none turned on, the next
// minor signs with the person's computer, which has no door: what a plugin may write here is a task or a note, no more.
pub(crate) fn let_in(
    state: &State,
    record: &Installed,
    agent: Option<&DeviceId>,
    mut planned: Planned,
) -> Result<Planned, Fault> {
    match agent {
        Some(agent) if !planned.ops.iter().all(|op| state.door_lets(agent, op)) => {
            return Err(Refused::Unfit.into());
        }
        None if !record.speaks_next() => return Err(Refused::AgentsOff.into()),
        _ => {}
    }
    planned.telling = state.telling(&planned.ops);
    Ok(planned)
}

pub(crate) fn unwritten(error: tisty_core::Error) -> Fault {
    let why = Refusal::from(error);
    match why.code {
        "storeBusy" => because(Refused::Busy, why),
        _ => failed(why),
    }
}

#[cfg(not(tisty_flag = "plugin_api_next"))]
pub(crate) fn written_here(_: &mut Session, _: &Installed, _: Planned) -> Result<Written, Fault> {
    Err(Refused::AgentsOff.into())
}

/// Signed by the person's computer in the name of the plugin, with no assistant turned on.
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn written_here(
    now: &mut Session,
    record: &Installed,
    planned: Planned,
) -> Result<Written, Fault> {
    let said = planned.said()?;
    let Planned {
        about,
        named,
        ops,
        from,
        telling,
        ..
    } = planned;
    let whence = Whence {
        way: None,
        talks: crate::plugins::kept::talked::converses(record),
    };
    let mut there = None;
    let mut why = None;
    let written = now
        .words_from(whence, |now| {
            now.as_plugin(&record.id, |now| {
                now.telling(telling, |now| {
                    now.commit_unless(ops, |events| match &from {
                        None if named != about => {
                            why = no_note_on(events, record, about);
                            why.is_some()
                        }
                        None => State::gone_from(events, about),
                        Some(from) => {
                            there = there_by_now(events, record, from);
                            there.is_some()
                        }
                    })
                })
            })
        })
        .map_err(unwritten)?;
    match there {
        Some(there) => there,
        None if !written => Err(why.unwrap_or(Refused::Missing).into()),
        None => Ok(Written {
            said,
            told: Some(about),
        }),
    }
}

pub(crate) fn written(
    paths: &Paths,
    agent: &DeviceId,
    record: &Installed,
    planned: Planned,
) -> Result<Written, Fault> {
    let said = planned.said()?;
    let key = tisty_core::signing::mine(paths, agent);
    let mut store = Store::open(paths.store(), agent.clone())
        .map_err(unwritten)?
        .signing_with(key)
        .speaking_through(Some(through_plugin(&record.id)));
    store.words_from(Some(Whence {
        way: None,
        talks: crate::plugins::kept::talked::converses(record),
    }));
    store.telling(planned.telling);
    match planned.from {
        None if planned.named != planned.about => {
            let mut why = None;
            store
                .write_unless(planned.ops, |events| {
                    why = no_note_on(events, record, planned.about);
                    why.is_some()
                })
                .map_err(unwritten)?;
            if let Some(why) = why {
                return Err(why.into());
            }
        }
        None => {
            let about = planned.about;
            let written = store.write_on(planned.ops, about).map_err(unwritten)?;
            if written.is_none() {
                return Err(Refused::Missing.into());
            }
        }
        Some(from) => {
            let mut there = None;
            // Looked at again with the store held: two calls at once must not both get through.
            store
                .write_unless(planned.ops, |events| {
                    there = there_by_now(events, record, &from);
                    there.is_some()
                })
                .map_err(unwritten)?;
            if let Some(there) = there {
                return there;
            }
        }
    }
    tisty_core::api::syncing::stirring::stir(paths);
    Ok(Written {
        said,
        told: Some(planned.about),
    })
}
