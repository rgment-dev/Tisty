use std::collections::BTreeSet;

use serde_json::Value;
use tisty_core::api::tasks::{stages, task_docs};
use tisty_core::event::{StepAdd, StepRef, StepText, TaskMove, TaskPatch};
use tisty_core::model::{ListId, Priority, Step, StepId, Tag, TaskId};
use tisty_core::{Op, State, Task};
use tisty_plugin::calls::tasks::Priority as Asked;
use tisty_plugin::calls::tending::{StepChange, TasksUpdate};
use tisty_plugin::calls::{Change, Day, Fault, Id, Line, Refused};
use tisty_session::Desk;
use ulid::Ulid;

use super::closing::later;
use super::undoing::Back;
use super::{TRIES, Tended, Tending, persons_to_answer, unwritten};
use crate::Session;
use crate::plugin_undo::Did;

impl Tending<'_> {
    pub(super) fn changed(&self, args: &Value) -> Result<Tended, Fault> {
        let id = tisty_plugin::calls::read::<TasksUpdate>(args)?.id.0;
        self.paced()?;
        for _ in 0..TRIES {
            crate::plugin_bridge::caught_up(self.session)?;
            let mut now = crate::held(self.session);
            let was = self.open(&now.state, id)?.clone();
            let ops = self.planned(&now.state, &was, tisty_plugin::calls::read(args)?)?;
            if ops.is_empty() {
                return Ok(Tended::nothing(id));
            }
            self.standing()?;
            if self.written(&mut now, &was, ops)? {
                let is = now.state.tasks.get(&id).ok_or(Refused::Missing)?.clone();
                let back = Back::Changed(Box::new((was, is)));
                return Ok(Tended {
                    things: vec![id],
                    told: Some((Did::TaskChanged, back)),
                });
            }
            now.fell_behind();
        }
        Err(Refused::Busy.into())
    }

    pub(super) fn open<'a>(&self, state: &'a State, id: TaskId) -> Result<&'a Task, Refused> {
        let task = self.task(state, id)?;
        task.is_open().then_some(task).ok_or(Refused::Locked)
    }

    /// Whether it was written: not when the task stopped being as it was judged before the store was held.
    fn written(&self, now: &mut Session, was: &Task, ops: Vec<Op>) -> Result<bool, Fault> {
        let steps = ops.iter().any(of_a_step);
        let into = ops.iter().find_map(|op| match op {
            Op::TaskMove { d, .. } => d.list.flatten(),
            _ => None,
        });
        self.signing(now, |now| {
            let written = now
                .commit_unless(ops, |events| {
                    let held = State::replay(events);
                    let stands = held.tasks.get(&was.id).is_some_and(|is| same(was, is));
                    !stands || into.is_some_and(|list| !takes(&held, list))
                })
                .map_err(unwritten)?;
            if written && steps {
                follow(now, was);
            }
            Ok(written)
        })
    }

    fn planned(&self, state: &State, task: &Task, asked: TasksUpdate) -> Result<Vec<Op>, Fault> {
        let id = task.id;
        let mut ops = Vec::new();
        let reminders = asked
            .reminders
            .0
            .map(|all| all.into_iter().map(rings).collect::<Result<Vec<_>, _>>())
            .transpose()?
            .map(|mut all| {
                all.sort_by_key(|one| one.at);
                all.dedup_by_key(|one| one.at);
                // One that stays is kept as it was written, with the zone it rings in.
                for one in &mut all {
                    if let Some(had) = task.reminders.iter().find(|had| had.at == one.at) {
                        *one = had.clone();
                    }
                }
                all
            })
            .filter(|all| *all != task.reminders);
        let new = |one| !task.reminders.contains(one);
        if reminders.iter().flatten().any(new) {
            crate::plugin_tasks::may_ring(self.record)?;
        }
        let patch = TaskPatch {
            title: asked
                .title
                .0
                .map(Line::into_string)
                .filter(|title| *title != task.title),
            date: day(asked.day).filter(|day| *day != task.date),
            deadline: day(asked.deadline).filter(|day| *day != task.deadline),
            priority: match asked.priority {
                Change::Keep => None,
                Change::Clear => Some(Priority::Unset),
                Change::Set(one) => Some(priority(one)),
            }
            .filter(|one| *one != task.priority),
            tags: tagged(task, asked.add_tags.0, asked.remove_tags.0)?,
            reminders,
            ..TaskPatch::default()
        };
        if patch != TaskPatch::default() {
            ops.push(Op::TaskUpdate { id, d: patch });
        }
        if let Some(list) = self.filed(state, asked.list)?.filter(|to| *to != task.list) {
            let d = TaskMove {
                list: Some(list),
                ..TaskMove::default()
            };
            ops.push(Op::TaskMove { id, d });
        }
        if let Some(steps) = asked.steps.0 {
            ops.extend(stepped(state, task, steps)?);
        }
        Ok(ops)
    }

    fn filed(&self, state: &State, to: Change<Id>) -> Result<Option<Option<ListId>>, Fault> {
        match to {
            Change::Keep => Ok(None),
            Change::Clear if self.reached(None) => Ok(Some(None)),
            Change::Clear => Err(Fault::invalid("list")),
            Change::Set(Id(list)) if takes(state, list) && self.reached(Some(list)) => {
                Ok(Some(Some(list)))
            }
            Change::Set(_) => Err(Refused::Missing.into()),
        }
    }
}

fn takes(state: &State, list: ListId) -> bool {
    state.lists.get(&list).is_some_and(|one| !one.archived)
}

/// All that what may be done to it was judged by.
fn same(was: &Task, is: &Task) -> bool {
    was.list == is.list
        && was.status == is.status
        && was.put_away() == is.put_away()
        && was.resolved.is_some() == is.resolved.is_some()
        && was.tags == is.tags
        && was.reminders == is.reminders
        && was.steps == is.steps
}

const fn of_a_step(op: &Op) -> bool {
    matches!(
        op,
        Op::StepAdd { .. }
            | Op::StepText { .. }
            | Op::StepDone { .. }
            | Op::StepUndone { .. }
            | Op::StepRemove { .. }
    )
}

fn day(to: Change<Day>) -> Option<Option<tisty_core::DateSpec>> {
    match to {
        Change::Keep => None,
        Change::Clear => Some(None),
        Change::Set(day) => Some(Some(crate::plugin_tasks::spec(day))),
    }
}

/// A reminder with no hour would ring at midnight, which nobody means.
fn rings(at: Day) -> Result<tisty_core::DateSpec, Fault> {
    match at {
        Day::At(_) => Ok(crate::plugin_tasks::spec(at)),
        Day::Whole(_) => Err(Fault::invalid("reminders")),
    }
}

const fn priority(one: Asked) -> Priority {
    match one {
        Asked::Do => Priority::Do,
        Asked::Decide => Priority::Decide,
        Asked::Delegate => Priority::Delegate,
        Asked::Minor => Priority::Minor,
    }
}

fn tagged<const N: usize>(
    task: &Task,
    add: Option<impl IntoIterator<Item = Line<N>>>,
    remove: Option<impl IntoIterator<Item = Line<N>>>,
) -> Result<Option<Vec<Tag>>, Fault> {
    let mut tags = task.tags.clone();
    for one in remove.into_iter().flatten() {
        let gone = Tag::new(one.as_str()).map_err(|_| Fault::invalid("removeTags"))?;
        tags.retain(|kept| *kept != gone);
    }
    for one in add.into_iter().flatten() {
        let tag = Tag::written(one.as_str()).map_err(|_| Fault::invalid("addTags"))?;
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    Ok((tags != task.tags).then_some(tags))
}

fn stepped(
    state: &State,
    task: &Task,
    steps: impl IntoIterator<Item = StepChange>,
) -> Result<Vec<Op>, Fault> {
    // The person was told it is done and has not answered: changing what it was made of answers for them.
    if task.resolved.is_some() {
        return Err(persons_to_answer());
    }
    let id = task.id;
    let mut order = state.step_order_between(id, task.steps.last().map(|one| one.id), None);
    let mut named = BTreeSet::new();
    let mut ops = Vec::new();
    for StepChange {
        id: which,
        text,
        done,
        remove,
    } in steps
    {
        let text = text.0.map(Line::into_string);
        let gone = remove.0 == Some(true);
        if gone && (text.is_some() || done.0.is_some()) {
            return Err(Fault::invalid("steps"));
        }
        let Some(which) = which.0 else {
            let text = text
                .filter(|_| !gone)
                .ok_or_else(|| Fault::invalid("steps"))?;
            let step = Ulid::generate();
            let d = StepAdd {
                step,
                text,
                order: order.clone(),
            };
            order = tisty_core::order::after(&order);
            ops.push(Op::StepAdd { id, d });
            if done.0 == Some(true) {
                let d = StepRef { step };
                ops.push(Op::StepDone { id, d });
            }
            continue;
        };
        let which: StepId = which.as_str().parse().map_err(|_| Refused::Missing)?;
        let step = task.step(which).ok_or(Refused::Missing)?;
        if !named.insert(which) {
            return Err(Fault::invalid("steps"));
        }
        ops.extend(changed_step(task, step, text, done.0, gone)?);
    }
    Ok(ops)
}

fn changed_step(
    task: &Task,
    step: &Step,
    text: Option<String>,
    done: Option<bool>,
    gone: bool,
) -> Result<Vec<Op>, Fault> {
    let id = task.id;
    let text = text.filter(|text| *text != step.text);
    let done = done.filter(|done| *done != step.done || step.said);
    if text.is_none() && done.is_none() && !gone {
        return Ok(Vec::new());
    }
    let answers = step.said && !step.done;
    // Its notes, its records, its page or why it was set aside would be left with nothing to belong to.
    if answers || (gone && task.step_kept(step.id)) {
        return Err(persons_to_answer());
    }
    let d = StepRef { step: step.id };
    if gone {
        return Ok(vec![Op::StepRemove { id, d }]);
    }
    let reworded = text.map(|text| Op::StepText {
        id,
        d: StepText {
            step: step.id,
            text,
        },
    });
    let ticked = done
        .filter(|done| *done != step.done)
        .map(|done| match done {
            true => Op::StepDone { id, d },
            false => Op::StepUndone { id, d },
        });
    Ok(reworded.into_iter().chain(ticked).collect())
}

/// The page of the task shows its steps as boxes, so it says them as they are by now. One the person closed stays.
pub(super) fn follow(now: &mut Session, was: &Task) {
    let id = was.id;
    let open = task_docs::of(&now.state, task_docs::owner(&now.state, id))
        .is_some_and(|kept| !now.state.written_shut(kept.id));
    // Every turn of a routine writes on one page, which is by now that of the turn after this one.
    let last = later(&now.state, id).next().is_none();
    if !open || !last {
        now.page_settled(id);
        return;
    }
    let (paths, store, _) = now.page_and_store();
    let wrote = task_docs::wrote(paths, store, id, |body, is| Some(boxes(body, was, is)));
    if let Err(e) = wrote {
        tisty_core::witness::warn(
            tisty_core::witness::channel::STORE,
            "a task's page could not show the steps a plugin changed",
            &[("why", tisty_core::witness::Fact::Why(e.to_string()))],
        );
    }
    now.page_settled(id);
}

fn boxes(body: &str, was: &Task, is: &Task) -> String {
    // A ticked box is never reworded nor taken off, so those that change are opened first.
    let mut open = was.clone();
    let mut gone = Vec::new();
    let mut reworded = Vec::new();
    for step in &mut open.steps {
        match is.step(step.id) {
            None => gone.push(step.id),
            Some(now) if now.text != step.text => {
                reworded.push((step.id, stages::title(&now.text)))
            }
            Some(_) => continue,
        }
        step.done = false;
    }
    let mut body = stages::ticked_in_place(&open, body);
    for (step, text) in reworded {
        if let Some(said) = stages::reworded(&body, &open, step, &text) {
            body = said;
            if let Some(one) = open.steps.iter_mut().find(|one| one.id == step) {
                one.text = text;
            }
        }
    }
    if !gone.is_empty() {
        body = stages::unplanned(&body, &open, &gone);
    }
    stages::ticked(is, &body)
}
