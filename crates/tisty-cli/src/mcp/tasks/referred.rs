//! References written through `task_update` and `task_create`: several in one call, all or none.

use serde_json::{Value, json};
use tisty_core::api::documents::{address, attach};
use tisty_core::api::links::refs::extract;
use tisty_core::api::mcp::agent;
use tisty_core::api::tasks::link_kind::{mistaken, recognise};
use tisty_core::api::tasks::record_link::is_full_commit;
use tisty_core::api::tasks::references::{
    self, Change, Gathered, Origin, Placed, RefId, RefKind, Refused as Kept,
};
use tisty_core::model::{RecordId, Step, StepId, Task, TaskId};
use tisty_core::{DeviceId, Event, Op, Paths, Pen, State, Store};

use super::super::jsonrpc::told;
use super::super::layer_refs::{Held, Refs, open_alike, referred_called, referred_names};
use super::super::mistaken::not_a_task_id;
use super::super::{Refused, gone, hitch, moved, opened, text};
use super::reference_items::{Added, Changed, Items, Place, is_an_address};
use super::reference_reading::{as_shown, fields_of, label_of, out_of_sight, what_of};

enum How {
    Added,
    /// What it said before, when this changed it.
    Updated(Gathered),
    Same,
    StaysOnTheTask,
    Raised(Gathered),
    Recorded(RecordId),
    Retargeted(Gathered),
    Carried(Gathered, TaskId),
    /// It was in the other task already, so only this one's went.
    Joined(Gathered, TaskId),
    Removed(Gathered),
}

struct Done {
    task: TaskId,
    id: RefId,
    how: How,
    /// The kind its address reads as, when the call said another.
    seen: Option<&'static str>,
}

/// References worked out against a state that already holds the ones before them in the call.
pub(in crate::mcp) struct Plan<'a> {
    paths: &'a Paths,
    state: State,
    by: DeviceId,
    here: DeviceId,
    ops: Vec<Op>,
    done: Vec<Done>,
}

/// What `task_update` was asked of its references, checked without writing any of it.
pub(in crate::mcp) fn checked(paths: &Paths, args: &Value, items: &Items) -> Result<(), Refused> {
    let (state, store) = opened(paths)?;
    let id = reached(&state, args)?;
    Plan::on(paths, state, &store)?.all(id, items)
}

pub(in crate::mcp) fn update(paths: &Paths, args: &Value, items: &Items) -> Result<Value, Refused> {
    let (state, mut store) = opened(paths)?;
    let id = reached(&state, args)?;
    let mut plan = Plan::on(paths, state, &store)?;
    plan.all(id, items)?;
    plan.write(&mut store, id)?;
    plan.told(id)
}

// A closed task takes references: they change nothing of how it ended.
fn reached(state: &State, args: &Value) -> Result<TaskId, Refused> {
    let said = text(args, "task").unwrap_or_default();
    super::chores::seen_task(state, &said).map(|(id, _)| id)
}

/// What an answer tells of the references: in words, as they stand and as they were.
struct Said {
    lines: Vec<String>,
    set: Vec<Value>,
    before: Vec<Value>,
}

impl<'a> Plan<'a> {
    pub(in crate::mcp) fn on(
        paths: &'a Paths,
        state: State,
        store: &Store,
    ) -> Result<Self, Refused> {
        let config = tisty_core::Config::load_or_init(paths).map_err(hitch)?;
        Ok(Self {
            paths,
            state,
            by: store.device().clone(),
            here: config.device_id,
            ops: Vec::new(),
            done: Vec::new(),
        })
    }

    /// Takes in what the same batch writes first, such as the task the references go on.
    pub(in crate::mcp) fn after(&mut self, ops: &[Op]) {
        for op in ops {
            let event = Event::new(self.by.clone(), jiff::Timestamp::now(), op.clone());
            self.state.apply(&event);
        }
    }

    pub(in crate::mcp) fn into_ops(self) -> Vec<Op> {
        self.ops
    }

    pub(in crate::mcp) fn all(&mut self, task: TaskId, items: &Items) -> Result<(), Refused> {
        for one in &items.add {
            self.add(task, one)?;
        }
        for one in &items.change {
            self.change(task, one)?;
        }
        for (place, said) in &items.remove {
            self.remove(task, *place, said)?;
        }
        Ok(())
    }

    fn task(&self, id: TaskId) -> Result<&Task, Refused> {
        self.state
            .tasks
            .get(&id)
            .ok_or_else(|| gone(&self.state, &id.to_string()))
    }

    fn keep(&mut self, ops: Vec<Op>) {
        self.after(&ops);
        self.ops.extend(ops);
    }

    fn leads_out_of_sight(&self, one: &Gathered) -> bool {
        one.target
            .as_deref()
            .is_some_and(|at| out_of_sight(&self.state, at))
    }

    // However a hidden task was named, it reads as one that is not there.
    fn within_sight(
        &self,
        id: TaskId,
        place: Place,
        said: &str,
        ops: &[Op],
    ) -> Result<(), Refused> {
        let away = ops.iter().any(|op| match op {
            Op::TaskRef { d, .. } => d
                .target
                .as_deref()
                .is_some_and(|at| out_of_sight(&self.state, at)),
            _ => false,
        });
        match away {
            true => Err(self.refused(id, place, said, Kept::NoTarget)),
            false => Ok(()),
        }
    }

    fn done(&mut self, task: TaskId, id: RefId, how: How) {
        self.done.push(Done {
            task,
            id,
            how,
            seen: None,
        });
    }

    fn standing(&self, task: TaskId, id: RefId) -> Option<Gathered> {
        let mut found = references::gathered(&self.state, None, self.state.tasks.get(&task)?)
            .into_iter()
            .find(|one| one.id == id && one.from == Origin::Reference)?;
        as_shown(&self.state, &mut found);
        Some(found)
    }

    fn add(&mut self, id: TaskId, one: &Added) -> Result<(), Refused> {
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

    fn change(&mut self, id: TaskId, one: &Changed) -> Result<(), Refused> {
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

    fn remove(&mut self, id: TaskId, place: Place, said: &str) -> Result<(), Refused> {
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

    // A link only written in the task's words becomes a reference the first time it is changed.
    fn held(&mut self, id: TaskId, place: Place, said: &str) -> Result<RefId, Refused> {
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

    fn called(&self, id: TaskId, place: Place, said: &str) -> Result<(RefId, Origin), Refused> {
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
    fn moved_to(&self, id: TaskId, one: &Changed) -> Result<Option<TaskId>, Refused> {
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

    fn meant(&self, id: TaskId, one: &Added) -> Result<references::Asked, Refused> {
        let task = self.task(id)?;
        let place = one.place;
        let step = match &one.step {
            Some(said) => Some(
                step_called(task, said)
                    .map_err(|why| place.refused(why))?
                    .id,
            ),
            None => None,
        };
        let mut asked = references::Asked {
            step,
            kind: one.kind,
            title: one.title.clone(),
            repo: one.repo.clone(),
            agent: one.agent.clone(),
            ..references::Asked::default()
        };
        let target = one.target.as_str();
        if is_an_address(target) {
            asked.target = Some(target.to_string());
            return Ok(asked);
        }
        let named = one.kind.or_else(|| read_alone(target, one.repo.as_deref()));
        let needs_repo = |what: &str| {
            place.refused(match place.changes() {
                true => format!(
                    "{target:?} is {what}, and this reference names no repo: send its URL instead."
                ),
                false => format!(
                    "{target:?} is {what}, so it needs `repo`: `host/owner/name`, as its web \
                     address names it."
                ),
            })
        };
        match named {
            Some(RefKind::Commit) => {
                if !is_full_commit(target) {
                    return Err(place.refused(format!(
                        "{target:?} is not a whole commit: send its full hash, as `git rev-parse` \
                         prints it, or its URL."
                    )));
                }
                asked.commit = Some(target.to_string());
                if one.repo.is_none() {
                    return Err(needs_repo("a commit's hash"));
                }
            }
            Some(kind @ (RefKind::Branch | RefKind::Worktree)) => {
                asked.branch = Some(target.to_string());
                if one.repo.is_none() {
                    return Err(needs_repo("a branch's name"));
                }
                asked.computer = (kind == RefKind::Worktree).then(|| self.here.clone());
            }
            Some(RefKind::Session) => {
                let mine = super::super::speaking_through();
                let own = one.agent.is_none();
                let Some(client) = one.agent.clone().or(mine) else {
                    return Err(place.refused(
                        "a session needs `agent`, the client it is of, such as `claude-code` or \
                         `codex`: yours did not say its name.",
                    ));
                };
                let client = agent::client_id(&client).map_or(client, str::to_string);
                asked.agent = Some(client);
                asked.session = Some(target.to_string());
                asked.computer = own.then(|| self.here.clone());
            }
            Some(RefKind::Doc) => {
                let file = target.strip_suffix(".md").unwrap_or(target);
                asked.target = Some(address::of_file(file));
            }
            Some(RefKind::Task) => asked.target = Some(address::of_task(target)),
            Some(RefKind::File) => {
                let (at, label) = self.attachment(task, target).ok_or_else(|| {
                    place.refused(format!(
                        "{target:?} is no attachment here: `file_transfer` (`action: \"attach\"`) \
                         brings the file first, and its answer gives the name, `at`."
                    ))
                })?;
                asked.target = Some(at);
                asked.title = asked.title.or(label);
            }
            Some(RefKind::Other) => {
                asked.title = Some(match &one.title {
                    Some(title) if title != target => format!("{title}: {target}"),
                    _ => target.to_string(),
                });
            }
            Some(kind) => {
                return Err(place.refused(format!(
                    "a {} is told by its URL, and {target:?} is none. Send its URL, or keep it as \
                     a line of text with `kind: \"other\"`.",
                    kind.name()
                )));
            }
            None if is_full_commit(target) => return Err(needs_repo("a commit's hash")),
            None => {
                return Err(place.refused(format!(
                    "{target:?} does not say what it is: send `kind`, one of `branch`, `worktree`, \
                     `session`, `file` or `other`, or its URL."
                )));
            }
        }
        Ok(asked)
    }

    // By the name it is kept under, or by the one its note shows it with.
    fn attachment(&self, task: &Task, said: &str) -> Option<(String, Option<String>)> {
        let sought = tisty_core::text::folded(said);
        let mut words: Vec<&str> = task.log.iter().map(|one| one.body.as_str()).collect();
        words.extend(task.description.as_deref());
        let linked = words
            .iter()
            .flat_map(|body| extract(body))
            .filter(|one| attach::names_an_attachment(&one.target))
            .find(|one| {
                attach::leaf_of(&one.target) == attach::leaf_of(said).or(Some(said))
                    || one
                        .label
                        .as_deref()
                        .is_some_and(|label| tisty_core::text::folded(label) == sought)
            });
        if let Some(one) = linked {
            return Some((attach::canonical(&one.target)?, one.label));
        }
        let at = match attach::names_an_attachment(said) {
            true => attach::canonical(said)?,
            false => attach::canonical(&format!("attachments/{said}"))?,
        };
        let also = super::super::papers::reading::synced_place(self.paths)
            .ok()
            .flatten();
        attach::found_within(&at, self.paths.data(), also.as_deref()).map(|_| (at, None))
    }

    fn refused(&self, id: TaskId, place: Place, said: &str, why: Kept) -> Refused {
        let task = self.state.tasks.get(&id);
        let named = |reference: RefId| {
            let all: Vec<RefId> = task
                .map(|one| one.referred.iter().map(|one| one.id).collect())
                .unwrap_or_default();
            referred_names(&all).remove(&reference).unwrap_or_default()
        };
        let recorded = |record: RecordId| task.map(|one| Refs::of(one).of_id(record));
        match why {
            Kept::NoTask | Kept::PutAway => gone(&self.state, &id.to_string()),
            Kept::Recorded(record) => place.refused(format!(
                "{said:?} is already {} of this task, a record: it stays one, and `task_note` \
                 (`record`) moves it on.",
                recorded(record).unwrap_or_default()
            )),
            Kept::Already(other) => place.refused(format!(
                "the task already refers to that, as {}: change that one, and take this one off \
                 with `remove_references`.",
                named(other)
            )),
            Kept::NoTarget => place.refused(format!(
                "{said:?} is no document or task here: `workspace_search` finds its ID."
            )),
            Kept::NotATarget => place.refused(format!(
                "{said:?} is not an address a reference keeps: a web address, or a document, a \
                 task or an attachment of Tisty. A folder or a file of this computer is never \
                 kept, since what is written here reaches every computer of the person."
            )),
            Kept::NotASession => place.refused(format!(
                "{said:?} is not a session id as its client writes them. `agent` says whose it is \
                 when it is not yours."
            )),
            Kept::NotARepo => place.refused(
                "`repo` reads as `host/owner/name`, as its web address names it, never a folder.",
            ),
            Kept::NotAnAgent => {
                place.refused("`agent` is a client's name, such as `claude-code` or `codex`.")
            }
            Kept::NotATitle => place.refused("`title` is one line of 300 characters at most."),
            other => place.refused(format!("{other}, and {said:?} was sent.")),
        }
    }

    pub(in crate::mcp) fn write(&mut self, store: &mut Store, id: TaskId) -> Result<(), Refused> {
        if self.ops.is_empty() {
            return Ok(());
        }
        let touched: Vec<TaskId> = self
            .done
            .iter()
            .flat_map(|one| {
                let other = match one.how {
                    How::Carried(_, from) | How::Joined(_, from) => Some(from),
                    _ => None,
                };
                std::iter::once(one.task).chain(other)
            })
            .collect();
        let written = store
            .write_unless(std::mem::take(&mut self.ops), move |events| {
                let now = State::replay(events);
                touched
                    .iter()
                    .any(|id| now.tasks.get(id).is_none_or(Task::put_away))
            })
            .map_err(hitch)?;
        match written {
            Some(_) => Ok(()),
            None => Err(moved(self.task(id)?)),
        }
    }

    // Under each task's name once, since a new mother can bring them for every part.
    fn put_on_new(&self, whole: TaskId) -> Result<(String, Vec<Value>), Refused> {
        let mut set = self.said()?.set;
        let mut told = String::new();
        let mut last = None;
        for (one, entry) in self.done.iter().zip(&mut set) {
            if last == Some(one.task) {
                told.push(';');
            } else {
                if !told.is_empty() {
                    told.push('.');
                }
                told.push_str(&match one.task == whole {
                    true => " Its references:".to_string(),
                    false => format!(" References of its part {:?}:", self.task(one.task)?.title),
                });
                last = Some(one.task);
            }
            if one.task != whole {
                entry["task"] = json!(one.task.to_string());
            }
            let word = |key: &str| entry[key].as_str().unwrap_or_default().to_string();
            told.push_str(&format!(
                " {} [{}] {:?}",
                word("ref"),
                word("kind"),
                word("title")
            ));
            if entry.get("step").is_some() {
                told.push_str(&format!(" (step {})", word("step")));
            }
        }
        if !told.is_empty() {
            told.push('.');
        }
        Ok((told, set))
    }

    fn told(&self, id: TaskId) -> Result<Value, Refused> {
        let task = self.task(id)?;
        let Said { lines, set, before } = self.said()?;
        let mut kept = json!({ "id": id.to_string(), "title": task.title });
        if !set.is_empty() {
            kept["references_set"] = json!(set);
        }
        if !before.is_empty() {
            kept["was"] = json!({ "references": before });
        }
        let said = match lines.as_slice() {
            [one] => format!("On {:?}: {one}", task.title),
            many => format!("On {:?}:\n- {}", task.title, many.join("\n- ")),
        };
        Ok(told(said, kept))
    }

    /// Each reference as the answer tells it: in words, as it stands now and as it was.
    fn said(&self) -> Result<Said, Refused> {
        let mut lines = Vec::new();
        let mut set = Vec::new();
        let mut before = Vec::new();
        for one in &self.done {
            let task = self.task(one.task)?;
            let refs = Refs::of(task);
            if let How::Recorded(record) = one.how {
                let at = refs.of_id(record);
                let named = task.record(record).map_or(String::new(), |one| {
                    one.url.clone().unwrap_or_else(|| one.title.clone())
                });
                lines.push(format!(
                    "{named} is already {at} of this task, a record: nothing was added."
                ));
                set.push(json!({ "recorded": at }));
                continue;
            }
            if let How::Joined(was, from) = &one.how
                && task.record(one.id).is_some()
            {
                let at = refs.of_id(one.id);
                let left = self.task(*from)?;
                lines.push(format!(
                    "took off {}: {:?} keeps it already, as its record {at}.",
                    kind_and_label(was),
                    task.title
                ));
                set.push(json!({ "recorded": at, "task": one.task.to_string() }));
                let had = referred_names(&[was.id])
                    .remove(&was.id)
                    .unwrap_or_default();
                before.push(fields_of(was, &had, &Refs::of(left)));
                continue;
            }
            let own: Vec<RefId> = task.referred.iter().map(|one| one.id).collect();
            let now = self.standing(one.task, one.id);
            let shown = now.clone().or(match &one.how {
                How::Removed(was) => Some(was.clone()),
                _ => None,
            });
            let Some(shown) = shown else { continue };
            let name = |id: RefId, held: &[RefId]| {
                let all: Vec<RefId> = held.iter().copied().chain([id]).collect();
                referred_names(&all).remove(&id).unwrap_or_default()
            };
            let at = name(one.id, &own);
            let step = |id: Option<StepId>| match id {
                Some(id) => format!("step {}", refs.of_id(id)),
                None => "the task".to_string(),
            };
            let what = format!("{at} {}", kind_and_label(&shown));
            let mut entry = fields_of(&shown, &at, &refs);
            let mut line = match &one.how {
                How::Added => format!("added {what}, on {}.", step(shown.step)),
                How::Updated(_) => format!(
                    "changed {at}: it is {} now, on {}.",
                    kind_and_label(&shown),
                    step(shown.step)
                ),
                How::Same => format!("{what} was there already, just so: nothing changed."),
                How::StaysOnTheTask => format!(
                    "{what} already sits on the task, so it stays there: `change_references` \
                     (`ref`, `step`) moves it."
                ),
                How::Raised(was) => {
                    entry["raised"] = json!(true);
                    format!(
                        "{what} was on {}; it serves both steps, so it sits on the task now.",
                        step(was.step)
                    )
                }
                How::Retargeted(was) => {
                    let had = name(was.id, &own);
                    entry["was_ref"] = json!(had);
                    format!(
                        "{} points at {} now; its `ref` is {at}, not {had}.",
                        label_of(&shown),
                        what_of(&shown)
                    )
                }
                How::Carried(_, from) | How::Joined(_, from) => {
                    entry["task"] = json!(one.task.to_string());
                    let was_there = matches!(one.how, How::Joined(..));
                    format!(
                        "{what} moved from {:?} to {:?} [{}], on {}{}.",
                        self.task(*from)?.title,
                        task.title,
                        one.task,
                        step(shown.step),
                        if was_there {
                            ", which had it already"
                        } else {
                            ""
                        }
                    )
                }
                How::Removed(was) => {
                    let theirs = was
                        .by
                        .as_ref()
                        .is_some_and(|by| !self.state.assistants.contains(by));
                    match theirs {
                        true => format!("took off {what}, which the person had put there."),
                        false => format!("took off {what}."),
                    }
                }
                How::Recorded(_) => continue,
            };
            if let Some(seen) = one.seen {
                entry["reads_as"] = json!(seen);
                line.push_str(&format!(
                    " Its address reads as a {seen}: if so, `change_references` (`ref`, `kind`) \
                     sets it right."
                ));
            }

            match &one.how {
                How::Updated(was)
                | How::Raised(was)
                | How::Retargeted(was)
                | How::Carried(was, _)
                | How::Joined(was, _)
                | How::Removed(was) => {
                    let from = match one.how {
                        How::Carried(_, from) | How::Joined(_, from) => from,
                        _ => one.task,
                    };
                    let refs = Refs::of(self.task(from)?);
                    before.push(fields_of(was, &name(was.id, &own), &refs));
                }
                _ => {}
            }
            if !matches!(one.how, How::Removed(_)) {
                set.push(entry);
            }
            lines.push(line);
        }
        Ok(Said { lines, set, before })
    }
}

fn kind_and_label(one: &Gathered) -> String {
    format!("[{}] {:?}", one.kind.name(), label_of(one))
}

/// The references of a task being created, which comes first, and of its parts, in the same batch.
#[derive(Default)]
pub(in crate::mcp) struct OnNew {
    pub(in crate::mcp) ops: Vec<Op>,
    pub(in crate::mcp) said: String,
    pub(in crate::mcp) set: Vec<Value>,
}

pub(in crate::mcp) fn on_new(
    paths: &Paths,
    state: &State,
    store: &Store,
    written: &[Op],
    asked: &[(TaskId, Items)],
) -> Result<OnNew, Refused> {
    let Some((whole, _)) = asked
        .first()
        .filter(|_| asked.iter().any(|(_, one)| !one.is_empty()))
    else {
        return Ok(OnNew::default());
    };
    let mut plan = Plan::on(paths, state.clone(), store)?;
    plan.after(written);
    for (id, items) in asked {
        plan.all(*id, items)?;
    }
    let (said, set) = plan.put_on_new(*whole)?;

    Ok(OnNew {
        ops: plan.into_ops(),
        said,
        set,
    })
}

fn no_such(said: &str) -> String {
    format!(
        "this task has no reference {said:?}: `workspace_read` with `fields: [\"references\"]` \
         lists each with its `ref-…`."
    )
}

// A commit seen inside a pull request is a commit, though its address is the pull request's.
fn read_apart(said: RefKind, target: &str) -> Option<&'static str> {
    let within = ["/commits/", "/changes/"]
        .iter()
        .any(|one| target.contains(one));
    mistaken(said.name(), target).filter(|_| !(said == RefKind::Commit && within))
}

fn put_by(ops: &[Op], task: TaskId) -> Option<RefId> {
    ops.iter().find_map(|op| match op {
        Op::TaskRef { id, d } if *id == task && d.new => Some(d.reference),
        _ => None,
    })
}

fn read_alone(target: &str, repo: Option<&str>) -> Option<RefKind> {
    if target.starts_with("attachments/") {
        return Some(RefKind::File);
    }
    match RefKind::read(recognise(target, repo).kind) {
        RefKind::Other => None,
        kind => Some(kind),
    }
}

fn step_called<'t>(task: &'t Task, said: &str) -> Result<&'t Step, String> {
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

#[cfg(test)]
#[path = "referred_test.rs"]
mod tests;
