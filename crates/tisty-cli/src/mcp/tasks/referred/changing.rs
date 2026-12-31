use tisty_core::Op;
use tisty_core::api::tasks::references::{
    self, Change, Gathered, Origin, Placed, RefId, Refused as Kept,
};
use tisty_core::model::{StepId, TaskId};

use super::meaning::read_apart;
use super::naming::step_called;
use super::{Done, How, Plan};
use crate::mcp::kept::naming_tasks::gone;
use crate::mcp::kept::refused::Refused;
use crate::mcp::tasks::reference_items::{Added, Changed, Place, is_an_address};
use crate::mcp::tasks::reference_reading::label_of;

impl<'a> Plan<'a> {
    pub(super) fn add(&mut self, id: TaskId, one: &Added) -> Result<(), Refused> {
        let asked = self.meant(id, one)?;
        let (asked_on, target) = (asked.step, asked.target.clone());
        let placed = references::put(&self.state, id, asked, &self.by)
            .map_err(|why| self.refused(id, one.place, &one.target, why))?;
        let (reference, step, ops) = match placed {
            Placed::Recorded(record) => {
                self.done(id, record, How::Recorded(record));
                return Ok(());
            }
            Placed::Put {
                reference,
                step,
                ops,
            } => (reference, step, ops),
        };
        self.within_sight(id, one.place, &one.target, &ops)?;
        let was = self.standing(id, reference);
        let not_there = asked_on.is_some() && step.is_none();
        let how = match was {
            None => How::Added,
            Some(was) if not_there && was.step.is_some() => How::Raised(was),
            Some(_) if ops.is_empty() && not_there => How::StaysOnTheTask,
            Some(_) if ops.is_empty() => How::Same,
            Some(was) => How::Updated(was),
        };
        self.keep(ops);
        self.done.push(Done {
            task: id,
            id: reference,
            how,
            seen: one
                .kind
                .zip(target)
                .and_then(|(said, target)| read_apart(said, &target)),
        });
        Ok(())
    }

    pub(super) fn change(&mut self, id: TaskId, one: &Changed) -> Result<(), Refused> {
        let place = one.place;
        let to = self.moved_to(id, one)?;
        let step = match &one.step {
            None => None,
            Some(None) => Some(None),
            Some(Some(said)) => {
                let step = step_called(self.task(to.unwrap_or(id))?, said)
                    .map_err(|why| place.refused(why))?;
                Some(Some(step.id))
            }
        };
        let before = self.ops.len();
        let reference = self.held(id, place, &one.reference)?;
        let Some(was) = self.standing(id, reference) else {
            return Err(gone(&self.state, &id.to_string()));
        };
        let step_here = step.filter(|_| to.is_none());
        let now = self.changed(id, one, &was, step_here)?;
        // By what is written, since a title out of sight reads the same before and after.
        let how = match (now == reference, self.ops.len() == before) {
            (true, true) => How::Same,
            (true, false) => How::Updated(was.clone()),
            (false, _) => How::Retargeted(was.clone()),
        };
        let Some(to) = to else {
            self.done(id, now, how);
            return Ok(());
        };
        let already = self.already_on(to, id, now);
        let ops = references::carry(&self.state, id, now, to, step.flatten(), &self.by)
            .map_err(|why| self.refused(to, place, &one.reference, why))?;
        let landed = put_by(&ops, to);
        self.keep(ops);
        match landed {
            Some(landed) => self.done(to, landed, How::Carried(was, id)),
            None => self.done(to, already.unwrap_or(now), How::Joined(was, id)),
        }
        Ok(())
    }

    // What the other task keeps of the same thing: a reference, or a record, which lists it already.
    fn already_on(&self, to: TaskId, from: TaskId, reference: RefId) -> Option<RefId> {
        let one = self.standing(from, reference)?;
        let asked = references::Asked {
            kind: Some(one.kind),
            target: one.target,
            title: one.title,
            repo: one.repo,
            branch: one.branch,
            commit: one.commit,
            agent: one.agent,
            session: one.session.map(|id| id.as_str().to_string()),
            computer: one.computer,
            step: None,
        };
        match references::put(&self.state, to, asked, &self.by).ok()? {
            Placed::Recorded(record) => Some(record),
            Placed::Put { reference, .. } => Some(reference),
        }
    }

    // Changes everything but the task it is on, and gives the id it has after.
    fn changed(
        &mut self,
        id: TaskId,
        one: &Changed,
        was: &Gathered,
        step: Option<Option<StepId>>,
    ) -> Result<RefId, Refused> {
        let place = one.place;
        let mut change = Change {
            step,
            kind: one.kind,
            title: one.title.clone().map(Some),
            ..Change::default()
        };
        if let Some(target) = &one.target {
            let kept_kind = (!is_an_address(target)).then_some(was.kind);
            let asked = self.meant(
                id,
                &Added {
                    place,
                    target: target.clone(),
                    kind: one.kind.or(kept_kind),
                    title: one.title.clone(),
                    step: None,
                    repo: was.repo.clone().filter(|_| !is_an_address(target)),
                    agent: was.agent.clone(),
                },
            )?;
            if asked.target.is_none() || was.target.is_none() {
                return self.replaced(id, place, (was, target), asked, step);
            }
            change.target = asked.target;
            // What it was called says what it led to, and that is not for an agent to carry on.
            if self.leads_out_of_sight(was) {
                change.title = change.title.or(Some(None));
            }
        }
        let said = one.target.as_deref().unwrap_or(&one.reference);
        let ops = references::change(&self.state, id, was.id, change, &self.by)
            .map_err(|why| self.refused(id, place, said, why))?;
        self.within_sight(id, place, one.target.as_deref().unwrap_or_default(), &ops)?;
        let now = put_by(&ops, id).unwrap_or(was.id);
        self.keep(ops);
        Ok(now)
    }

    // One that has an address and one that has none are told by different fields, so it is made anew.
    fn replaced(
        &mut self,
        id: TaskId,
        place: Place,
        (was, target): (&Gathered, &str),
        mut asked: references::Asked,
        step: Option<Option<StepId>>,
    ) -> Result<RefId, Refused> {
        asked.step = step.unwrap_or(was.step);
        let said = self.task(id)?.referred.iter().find(|one| one.id == was.id);
        let own_title = said
            .filter(|_| !self.leads_out_of_sight(was))
            .and_then(|one| one.title.clone());
        asked.title = asked.title.or(own_title);
        let known: Vec<RefId> = self.task(id)?.referred.iter().map(|one| one.id).collect();
        let placed = references::put(&self.state, id, asked, &self.by)
            .map_err(|why| self.refused(id, place, target, why))?;
        let (now, ops) = match placed {
            Placed::Recorded(record) => {
                return Err(self.refused(id, place, target, Kept::Recorded(record)));
            }
            Placed::Put { reference, ops, .. } => (reference, ops),
        };
        self.within_sight(id, place, target, &ops)?;
        if now != was.id && known.contains(&now) {
            return Err(self.refused(id, place, target, Kept::Already(now)));
        }
        self.keep(ops);
        if now != was.id {
            let ops = references::remove(&self.state, id, was.id, &self.by)
                .map_err(|why| self.refused(id, place, &label_of(was), why))?;
            self.keep(ops);
        }
        Ok(now)
    }

    pub(super) fn remove(&mut self, id: TaskId, place: Place, said: &str) -> Result<(), Refused> {
        let reference = match self.called(id, place, said)? {
            (reference, Origin::Reference) => reference,
            (_, _) => {
                return Err(place.refused(format!(
                    "{said} is only a link in this task's words, not a reference put on it: it \
                     goes when those words change."
                )));
            }
        };
        let was = self.standing(id, reference);
        let ops = references::remove(&self.state, id, reference, &self.by)
            .map_err(|why| self.refused(id, place, said, why))?;
        self.keep(ops);
        if let Some(was) = was {
            self.done(id, reference, How::Removed(was));
        }
        Ok(())
    }
}

fn put_by(ops: &[Op], task: TaskId) -> Option<RefId> {
    ops.iter().find_map(|op| match op {
        Op::TaskRef { id, d } if *id == task && d.new => Some(d.reference),
        _ => None,
    })
}
