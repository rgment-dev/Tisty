use tisty_core::api::tasks::references::{self, Origin, Placed, RefId, RefKind, Refused as Kept};
use tisty_core::model::{Step, Task, TaskId};

use super::Plan;
use crate::mcp::kept::layer_refs::{Held, Refs, open_alike, referred_called};
use crate::mcp::kept::mistaken::not_a_task_id;
use crate::mcp::kept::naming_tasks::gone;
use crate::mcp::kept::refused::Refused;
use crate::mcp::tasks::reference_items::{Changed, Place};

impl<'a> Plan<'a> {
    // A link only written in the task's words becomes a reference the first time it is changed.
    pub(super) fn held(&mut self, id: TaskId, place: Place, said: &str) -> Result<RefId, Refused> {
        let (reference, from) = self.called(id, place, said)?;
        if from == Origin::Reference {
            return Ok(reference);
        }
        let docs = self.paths.docs();
        let link = references::gathered(&self.state, Some(&docs), self.task(id)?)
            .into_iter()
            .find(|one| one.id == reference)
            .ok_or_else(|| place.refused(no_such(said)))?;
        // A document or a task goes by the title it has, whatever the link called it.
        let named_by_itself = matches!(link.kind, RefKind::Doc | RefKind::Task);
        let asked = references::Asked {
            step: link.step,
            target: link.target.clone(),
            title: link.title.clone().filter(|_| !named_by_itself),
            ..references::Asked::default()
        };
        match references::put(&self.state, id, asked, &self.by)
            .map_err(|why| self.refused(id, place, said, why))?
        {
            Placed::Recorded(record) => Err(self.refused(id, place, said, Kept::Recorded(record))),
            Placed::Put { reference, ops, .. } => {
                self.within_sight(id, place, said, &ops)?;
                self.keep(ops);
                Ok(reference)
            }
        }
    }

    pub(super) fn called(
        &self,
        id: TaskId,
        place: Place,
        said: &str,
    ) -> Result<(RefId, Origin), Refused> {
        let task = self.task(id)?;
        let refs = Refs::of(task);
        match refs.find(task, said) {
            Some(Held::Record(_)) => {
                return Err(place.refused(format!(
                    "{said} is a record, with a stage: `task_note` (`record`, its `ref`) moves or \
                     renames it, and `stage: \"discarded\"` ends it; it is never removed."
                )));
            }
            Some(Held::Step(_)) => {
                return Err(place.refused(format!(
                    "{said} is a step: `task_edit_steps` changes it. A reference goes by its `ref-…`."
                )));
            }
            Some(Held::Note(_)) | None => {}
        }
        let own: Vec<RefId> = task.referred.iter().map(|one| one.id).collect();
        if let Some(id) = referred_called(&own, said) {
            return Ok((id, Origin::Reference));
        }
        let docs = self.paths.docs();
        let links: Vec<RefId> = references::gathered(&self.state, Some(&docs), task)
            .into_iter()
            .filter(|one| one.from == Origin::Link)
            .map(|one| one.id)
            .collect();
        referred_called(&links, said)
            .map(|id| (id, Origin::Link))
            .ok_or_else(|| place.refused(no_such(said)))
    }

    // Between a task, its mother and its mother's parts, which is where the same work is told.
    pub(super) fn moved_to(&self, id: TaskId, one: &Changed) -> Result<Option<TaskId>, Refused> {
        let Some(said) = &one.to else {
            return Ok(None);
        };
        let to = said
            .parse::<TaskId>()
            .map_err(|_| Refused::Tool(not_a_task_id(&self.state, said)))?;
        if to == id {
            return Ok(None);
        }
        let there = self
            .state
            .tasks
            .get(&to)
            .filter(|one| !one.put_away())
            .ok_or_else(|| gone(&self.state, said))?;
        let here = self.task(id)?;
        let kin = there.part_of == Some(id)
            || here.part_of == Some(to)
            || (here.part_of.is_some() && here.part_of == there.part_of);
        match kin {
            true => Ok(Some(to)),
            false => Err(one.place.refused(format!(
                "`to` takes the parent of {:?} or a part of it, and {:?} is neither: add it there \
                 with `add_references` in a call with that `task`.",
                here.title, there.title
            ))),
        }
    }
}

fn no_such(said: &str) -> String {
    format!(
        "this task has no reference {said:?}: `workspace_read` with `fields: [\"references\"]` \
         lists each with its `ref-…`."
    )
}

pub(super) fn step_called<'t>(task: &'t Task, said: &str) -> Result<&'t Step, String> {
    if let Some(step) = Refs::of(task).step(task, said) {
        return Ok(step);
    }
    open_alike(task, said)?.ok_or_else(|| {
        format!(
            "{:?} has no step {said:?}: name it by its exact text, or by its `s-…` once it has one.",
            task.title
        )
    })
}
