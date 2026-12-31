use tisty_core::api::tasks::task_docs;
use tisty_core::event::Event;
use tisty_core::model::{Task, TaskId};
use tisty_core::{DeviceId, Paths, State};

use super::seen_mark::{Heard, Seen, looked};
use super::touching::{backs_a_reference, touched_task, what_it_touched};
use crate::mcp::kept::hands::{hand, my_hand};

/// The open tasks an agent here worked on that a session without `since` names.
pub(in crate::mcp) const LEFT_NAMED: usize = 3;

pub(in crate::mcp) struct LeftOff {
    pub(in crate::mcp) seen: Option<Seen>,
    pub(in crate::mcp) looked_at: Option<jiff::Timestamp>,
    pub(in crate::mcp) heard: Heard,
    pub(in crate::mcp) at: Option<jiff::Timestamp>,
    pub(in crate::mcp) task: Option<TaskId>,
    pub(in crate::mcp) task_at: Option<jiff::Timestamp>,
    pub(in crate::mcp) ended: Option<TaskId>,
    /// The open tasks this client worked on here, newest first, at most as many as asked.
    pub(in crate::mcp) open: Vec<(TaskId, jiff::Timestamp)>,
}

pub(in crate::mcp) fn own_events_newest_first(
    paths: &Paths,
    agent: &DeviceId,
) -> impl Iterator<Item = Event> {
    tisty_core::store::segments_in(&paths.store().join(&agent.0))
        .unwrap_or_default()
        .into_iter()
        .rev()
        .flat_map(|segment| {
            tisty_core::store::read_tail(&segment, 0)
                .unwrap_or_default()
                .into_iter()
                .rev()
        })
}

pub(in crate::mcp) fn left_off<E: std::borrow::Borrow<Event>>(
    paths: &Paths,
    state: &State,
    mine_newest_first: impl Iterator<Item = E>,
    wanted: usize,
) -> LeftOff {
    let me = my_hand();
    let owners = task_docs::behind(state);
    let mut at = None;
    let mut ended = None;
    let mut open: Vec<(TaskId, jiff::Timestamp)> = Vec::new();
    let mut first = true;
    let mut newest_gone = false;
    for one in mine_newest_first.take(LOOKED_BACK) {
        let one = one.borrow();
        if hand(one.via.as_deref()) != me {
            continue;
        }
        let Some((named, id)) = what_it_touched(one) else {
            continue;
        };
        if !["task.", "doc.", "folder."]
            .iter()
            .any(|kind| named.starts_with(kind))
        {
            continue;
        }
        at.get_or_insert(one.timestamp);
        let Some(touched) = touched_task(state, &owners, &named, &id) else {
            continue;
        };
        if backs_a_reference(state, one) {
            continue;
        }
        if !worked_on(&named, touched, one.timestamp) {
            continue;
        }
        let still = match state.tasks.get(&touched) {
            Some(kept) => kept.is_open() && !kept.folded() && kept.resolved.is_none(),
            None => {
                // A task deleted since was still the last one worked on: no older one stands in.
                newest_gone |= std::mem::take(&mut first);
                if wanted == 1 && newest_gone {
                    break;
                }
                continue;
            }
        };
        // Only the newest one worked on is the task left off; older ones are named beside it.
        if std::mem::take(&mut first) && !still {
            ended = Some(touched);
        }
        if still && open.iter().all(|(was, _)| *was != touched) {
            open.push((touched, one.timestamp));
        }
        // Asked only for the task left off, the newest one worked on settles it.
        if open.len() >= wanted || (wanted == 1 && ended.is_some()) {
            break;
        }
    }
    let (task, task_at) = match ended.is_some() || newest_gone {
        true => (None, None),
        false => open
            .first()
            .map_or((None, None), |(id, at)| (Some(*id), Some(*at))),
    };
    let looked = looked(paths);
    let now = jiff::Timestamp::now();
    let (seen, looked_at, heard) = match looked {
        Some(one) if one.saying_again(now) => (one.was, one.was_at, one.was_heard),
        Some(one) => (Some(one.seen), one.at, one.heard),
        None => (None, None, Heard::new()),
    };
    LeftOff {
        seen,
        looked_at,
        heard,
        at,
        task,
        task_at,
        ended,
        open,
    }
}

// Making a task, or writing what it is, is not working on it: a tick, a note, its state or a record is.
const WORKED: [&str; 8] = [
    "task.step.done",
    "task.step.said",
    "task.step.drop",
    "task.log",
    "task.log.edit",
    "task.record",
    "task.record.stage",
    "task.resolve",
];

// Its page written: its state, or a note appended under the assistant's notes.
const PAGE_WRITTEN: [&str; 2] = ["task.paged", "doc.said"];

/// How many of its own latest events an agent's last task is looked for in.
const LOOKED_BACK: usize = 2_000;

/// A page written within this long of its task's making is that task being made.
const MAKING_SECONDS: i64 = 5;

fn worked_on(named: &str, task: TaskId, at: jiff::Timestamp) -> bool {
    if WORKED.contains(&named) {
        return true;
    }
    let made = i64::try_from(task.timestamp_ms()).unwrap_or(i64::MAX);
    PAGE_WRITTEN.contains(&named) && at.as_millisecond() - made > MAKING_SECONDS * 1_000
}

pub(in crate::mcp) fn last_task<'a>(state: &'a State, left: &LeftOff) -> Option<&'a Task> {
    state.tasks.get(&left.task?)
}

pub(in crate::mcp) fn ended_task<'a>(state: &'a State, left: &LeftOff) -> Option<&'a Task> {
    state.tasks.get(&left.ended?)
}
