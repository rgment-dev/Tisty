use std::collections::BTreeSet;
use std::sync::Mutex;

use tisty_core::event::{StepAdd, StepDrop, StepRef, StepText, TaskMove, TaskPatch, Telling};
use tisty_core::model::{Status, Step, StepId, Tag, TaskId};
use tisty_core::{Op, State, Task};

use super::changing::follow;
use super::closing::{ends, reopening};
use crate::{Answer, Refusal, Session};

/// What a plugin did to a task, kept so the person can take it back. Only what nobody touched since goes back.
pub(super) enum Back {
    /// As it was, and as it was left.
    Changed(Box<(Task, Task)>),
    Closed(Box<Task>),
    /// As it was closed, and what closes it so again.
    Reopened(Box<(Task, Vec<Op>)>),
}

impl Back {
    pub(super) fn title(&self) -> &str {
        match self {
            // The name the person knows it by: a new one may be that of another task.
            Self::Changed(both) => &both.0.title,
            Self::Closed(task) => &task.title,
            Self::Reopened(both) => &both.0.title,
        }
    }

    pub(super) fn taken(&self, session: &Mutex<Session>) -> Answer<()> {
        crate::session::caught_up(session)?;
        let mut now = crate::held(session);
        match self {
            Self::Changed(both) => put_back(&mut now, &both.0, &both.1),
            Self::Closed(left) => {
                let is = standing(&now.state, left.id)?;
                // Closed again since, it was the person or somebody else who did it, unless taking back a reopening did.
                let again = (left.completed_at, is.completed_at);
                let same =
                    again.0 == again.1 || now.tended.closed_again.get(&left.id) == Some(&again);
                if is.status != Status::Done || is.reopen_asked.is_some() || !same {
                    return Err(Refusal::of("undoGone"));
                }
                tisty_session::tasks::copies_read_again(&mut *now)?;
                let ops = reopening(&now.state, left.id);
                Ok(now.commit_all(ops)?)
            }
            Self::Reopened(both) => {
                let (was, back) = &**both;
                if !ends(&now.state, standing(&now.state, was.id)?) {
                    return Err(Refusal::of("undoGone"));
                }
                now.commit_all(back.clone())?;
                let is = standing(&now.state, was.id)?.completed_at;
                now.tended
                    .closed_again
                    .insert(was.id, (was.completed_at, is));
                Ok(())
            }
        }
    }
}

fn standing(state: &State, id: TaskId) -> Answer<&Task> {
    state
        .tasks
        .get(&id)
        .filter(|task| !task.put_away())
        .ok_or_else(|| Refusal::of("undoGone"))
}

fn put_back(now: &mut Session, was: &Task, left: &Task) -> Answer<()> {
    let is = standing(&now.state, was.id)?.clone();
    if !is.is_open() {
        return Err(Refusal::of("undoGone"));
    }
    let ops = back(&now.state, was, left, &is);
    if ops.is_empty() {
        return Err(Refusal::of("undoGone"));
    }
    let steps = ops
        .iter()
        .any(|op| !matches!(op, Op::TaskUpdate { .. } | Op::TaskMove { .. }));
    let told: BTreeSet<StepId> = was
        .steps
        .iter()
        .map(|one| one.id)
        .filter(|step| was.talked.contains(step))
        .collect();
    now.telling(Telling::These(told), |now| now.commit_all(ops))?;
    if steps {
        follow(now, &is);
    }
    Ok(())
}

/// Each thing it changed, back to what it was where it still says what the plugin left.
fn back(state: &State, was: &Task, left: &Task, is: &Task) -> Vec<Op> {
    let id = was.id;
    let mut ops = Vec::new();
    let patch = TaskPatch {
        title: stands(&was.title, &left.title, &is.title),
        date: stands(&was.date, &left.date, &is.date),
        deadline: stands(&was.deadline, &left.deadline, &is.deadline),
        priority: stands(&was.priority, &left.priority, &is.priority),
        reminders: stands(&was.reminders, &left.reminders, &is.reminders),
        tags: tags(&was.tags, &left.tags, &is.tags),
        ..TaskPatch::default()
    };
    if patch != TaskPatch::default() {
        ops.push(Op::TaskUpdate { id, d: patch });
    }
    let list = stands(&was.list, &left.list, &is.list).filter(|list| {
        list.is_none_or(|list| state.lists.get(&list).is_some_and(|one| !one.archived))
    });
    if list.is_some() {
        let d = TaskMove {
            list,
            ..TaskMove::default()
        };
        ops.push(Op::TaskMove { id, d });
    }
    let all: BTreeSet<StepId> = [was, left]
        .into_iter()
        .flat_map(|task| task.steps.iter().map(|one| one.id))
        .collect();
    for step in all {
        ops.extend(step_back(was, left, is, step));
    }
    ops
}

fn stands<T: PartialEq + Clone>(was: &T, left: &T, is: &T) -> Option<T> {
    (was != left && is == left).then(|| was.clone())
}

/// Those the person put on or took off since stay so.
fn tags(was: &[Tag], left: &[Tag], is: &[Tag]) -> Option<Vec<Tag>> {
    let put = |one: &Tag| left.contains(one) && !was.contains(one);
    let taken = |one: &&Tag| was.contains(one) && !left.contains(one) && !is.contains(one);
    let mut tags: Vec<Tag> = is.iter().filter(|one| !put(one)).cloned().collect();
    tags.extend(was.iter().filter(taken).cloned());
    match is == left {
        true => stands(&was.to_vec(), &left.to_vec(), &is.to_vec()),
        false => (tags != is).then_some(tags),
    }
}

fn step_back(was: &Task, left: &Task, is: &Task, step: StepId) -> Vec<Op> {
    let id = was.id;
    let d = StepRef { step };
    let says = |one: &Step| (one.text.clone(), one.done, one.said);
    match (was.step(step), left.step(step), is.step(step)) {
        (None, Some(left), Some(now)) if says(left) == says(now) && !is.step_kept(step) => {
            vec![Op::StepRemove { id, d }]
        }
        (Some(was), None, None) => {
            let add = StepAdd {
                step,
                text: was.text.clone(),
                order: was.order.clone(),
            };
            let ticked = was.done.then_some(Op::StepDone { id, d });
            std::iter::once(Op::StepAdd { id, d: add })
                .chain(ticked)
                .collect()
        }
        (Some(was), Some(left), Some(now)) if !(now.said && !now.done) => {
            let text = stands(&was.text, &left.text, &now.text).map(|text| Op::StepText {
                id,
                d: StepText { step, text },
            });
            let done = stands(&was.done, &left.done, &now.done).map(|done| match done {
                true => Op::StepDone { id, d },
                false => Op::StepUndone { id, d },
            });
            // Ticking it took away why it was set aside.
            let aside = was.dropped.as_ref().filter(|_| done.is_some());
            let aside = aside.map(|why| Op::StepDrop {
                id,
                d: StepDrop {
                    step,
                    why: why.why.clone(),
                    at: Some(why.at),
                    by: Some(why.by.clone()),
                    via: why.via.clone(),
                },
            });
            text.into_iter().chain(done).chain(aside).collect()
        }
        _ => Vec::new(),
    }
}
