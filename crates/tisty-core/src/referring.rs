use jiff::tz::TimeZone;
use tisty_markdown::refs::labelled;
use ulid::Ulid;

use crate::event::{DeviceId, Event, LogAdd, LogEdit, Op, Refer};
use crate::model::{
    LogEntry, RecordId, RefId, RefKind, Reference, SessionId, StepId, Task, TaskId,
};
use crate::record_link;
use crate::references::{Aim, id_of, place_of, place_of_record, stands_on};
use crate::state::State;

pub const TITLE_AT_MOST: usize = 300;

/// What is left of a backing note when the hand that takes its reference off may not empty it.
const TAKEN_OFF: &str = "—";

/// What to put on a task or a step. What is left out is read from the target, or stays as it was.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Asked {
    pub step: Option<StepId>,
    pub kind: Option<RefKind>,
    pub target: Option<String>,
    pub title: Option<String>,
    pub repo: Option<String>,
    pub branch: Option<String>,
    pub commit: Option<String>,
    pub agent: Option<String>,
    pub session: Option<String>,
    pub computer: Option<DeviceId>,
}

/// What to change of a reference; a null takes the value off, and a null step puts it on the task.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Change {
    pub step: Option<Option<StepId>>,
    pub kind: Option<RefKind>,
    pub target: Option<String>,
    pub title: Option<Option<String>>,
    pub repo: Option<Option<String>>,
    pub branch: Option<Option<String>>,
    pub commit: Option<Option<String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Placed {
    /// With no `ops` when the task already says all of it.
    Put {
        reference: RefId,
        step: Option<StepId>,
        ops: Vec<Op>,
    },
    /// The task keeps that pull request, issue or branch as a record, which already lists it.
    Recorded(RecordId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("there is no such task")]
    NoTask,
    #[error("the task was dropped or hidden, so it takes no references")]
    PutAway,
    #[error("the task has no such step")]
    NoStep,
    #[error("the task has no such reference")]
    NoReference,
    #[error("a reference needs a target, a session, a commit, a branch or a title")]
    Nothing,
    #[error("a target is a web address, or a document, a task or a file of Tisty")]
    NotATarget,
    #[error("nothing here answers to that document or task")]
    NoTarget,
    #[error("a task does not refer to itself")]
    Itself,
    #[error("a title is one line of 300 characters at most")]
    NotATitle,
    #[error("a repository reads as host/owner/name")]
    NotARepo,
    #[error("that is not a branch's name")]
    NotABranch,
    #[error("a commit is its full hash")]
    NotACommit,
    #[error("that is not an agent's name")]
    NotAnAgent,
    #[error("that is not a session's id")]
    NotASession,
    #[error("that is not a computer's id")]
    NotAComputer,
    #[error("the task already refers to that")]
    Already(RefId),
    #[error("the task already keeps that as a record")]
    Recorded(RecordId),
}

/// Puts a reference on a task, or adds what it did not say to the one already there. One asked for
/// on a second step belongs to the task; one on the task stays there until it is moved.
pub fn put(state: &State, task: TaskId, asked: Asked, by: &DeviceId) -> Result<Placed, Refused> {
    let task = standing(state, task)?;
    let asked = cleaned(asked)?;
    has_step(task, asked.step)?;
    let aim = aimed(state, task.id, asked.target.as_deref())?;
    let fresh = Reference {
        id: Ulid::nil(),
        step: asked.step,
        kind: read_kind(&asked, aim.as_ref())?.name().to_string(),
        target: aim.as_ref().map(Aim::target),
        title: asked.title.clone(),
        repo: asked.repo.clone(),
        branch: asked.branch.clone(),
        commit: asked.commit.clone(),
        agent: asked.agent.clone(),
        session: asked.session.clone(),
        computer: asked.computer.clone(),
        notes: Vec::new(),
        at: jiff::Timestamp::UNIX_EPOCH,
        by: by.clone(),
        via: None,
        again: None,
    };
    let place = place_of(state, &fresh);
    if let Some(id) = recorded_at(task, &place) {
        return Ok(Placed::Recorded(id));
    }
    if let Some(held) =
        held_on(state, task, &place, asked.step).or_else(|| held_at(state, task, &place))
    {
        let step = match (held.step, asked.step) {
            (Some(was), Some(now)) if was != now && task.step(was).is_some() => None,
            (Some(_), Some(now)) => Some(now),
            (was, _) => was,
        };
        let now = Reference {
            step,
            kind: asked
                .kind
                .map_or_else(|| held.kind.clone(), |one| one.name().to_string()),
            title: asked.title.or_else(|| held.title.clone()),
            repo: asked.repo.or_else(|| held.repo.clone()),
            branch: asked.branch.or_else(|| held.branch.clone()),
            commit: asked.commit.or_else(|| held.commit.clone()),
            computer: asked.computer.or_else(|| held.computer.clone()),
            ..held.clone()
        };
        return Ok(Placed::Put {
            reference: held.id,
            step,
            ops: asked_again(state, task, held, &now, by),
        });
    }
    let id = free_id(task, &place);
    let said = Refer {
        at: None,
        by: None,
        via: None,
        ..Refer::again(&Reference {
            id,
            ..fresh.clone()
        })
    };
    Ok(Placed::Put {
        reference: id,
        step: fresh.step,
        ops: backed(state, task.id, only_what_it_says(said), &fresh),
    })
}

/// Changes what a reference says or the step it is on. Another target, branch or commit is another
/// reference, so that one takes its place in the same batch, with the hand and the hour of the first.
pub fn change(
    state: &State,
    task: TaskId,
    reference: RefId,
    change: Change,
    by: &DeviceId,
) -> Result<Vec<Op>, Refused> {
    let task = standing(state, task)?;
    let held = held(task, reference)?;
    has_step(task, change.step.flatten())?;
    let said = cleaned(Asked {
        title: change.title.clone().flatten(),
        repo: change.repo.clone().flatten(),
        branch: change.branch.clone().flatten(),
        commit: change.commit.clone().flatten(),
        ..Asked::default()
    })?;
    let mut now = held.clone();
    if let Some(step) = change.step {
        now.step = step;
    }
    if let Some(kind) = change.kind {
        now.kind = kind.name().to_string();
    }
    if change.title.is_some() {
        now.title = said.title;
    }
    if change.repo.is_some() {
        now.repo = said.repo;
    }
    if change.branch.is_some() {
        now.branch = said.branch;
    }
    if change.commit.is_some() {
        now.commit = said.commit;
    }
    let aim = aimed(state, task.id, change.target.as_deref())?;
    if let Some(aim) = &aim {
        now.target = Some(aim.target());
    }
    if now.target.is_none() && says_nothing(&now) {
        return Err(Refused::Nothing);
    }
    let place = place_of(state, &now);
    if place == place_of(state, held) {
        return Ok(patched(state, task, held, &now, by));
    }
    if let Some(id) = recorded_at(task, &place) {
        return Err(Refused::Recorded(id));
    }
    if let Some(other) = held_at(state, task, &place).filter(|one| one.id != held.id) {
        return Err(Refused::Already(other.id));
    }
    let as_it_was_called = Reference {
        kind: held.kind.clone(),
        title: held.title.clone(),
        ..now.clone()
    };
    if place_of(state, &as_it_was_called) == place_of(state, held) {
        return Ok(patched(state, task, held, &now, by));
    }
    if let Some(aim) = aim.filter(|_| change.kind.is_none()) {
        now.kind = aim.kind().name().to_string();
    }
    let mut ops = taken_off(state, task, held, by);
    now.id = free_id(task, &place);
    now.notes = Vec::new();
    now.again = None;
    ops.extend(backed(state, task.id, Refer::again(&now), &now));
    Ok(ops)
}

/// Takes a reference off, and the link its notes carry for older builds. The trail keeps it told.
pub fn remove(
    state: &State,
    task: TaskId,
    reference: RefId,
    by: &DeviceId,
) -> Result<Vec<Op>, Refused> {
    let task = standing(state, task)?;
    Ok(taken_off(state, task, held(task, reference)?, by))
}

/// Moves a reference to another task, as from a part to its whole, in one batch and with the same id.
pub fn carry(
    state: &State,
    from: TaskId,
    reference: RefId,
    to: TaskId,
    step: Option<StepId>,
    by: &DeviceId,
) -> Result<Vec<Op>, Refused> {
    if from == to {
        let step = Some(step);
        let moved = Change {
            step,
            ..Change::default()
        };
        return change(state, from, reference, moved, by);
    }
    let from = standing(state, from)?;
    let to = standing(state, to)?;
    has_step(to, step)?;
    let was = held(from, reference)?;
    aimed(state, to.id, was.target.as_deref()).or_else(|why| match why {
        Refused::Itself => Err(why),
        _ => Ok(None),
    })?;
    let place = place_of(state, was);
    let mut ops = Vec::new();
    match (recorded_at(to, &place), held_at(state, to, &place)) {
        (Some(_), _) | (None, Some(_)) => {}
        (None, None) => {
            let now = Reference {
                id: free_id(to, &place),
                step,
                notes: Vec::new(),
                again: None,
                ..was.clone()
            };
            ops.extend(backed(state, to.id, Refer::again(&now), &now));
        }
    }
    ops.extend(taken_off(state, from, was, by));
    Ok(ops)
}

/// Points every reference that holds one of `going` at the attachment that takes its place.
pub fn repointed(
    state: &State,
    task: &Task,
    new_target: impl Fn(&str) -> Option<String>,
    by: &DeviceId,
) -> Vec<Op> {
    let mut ops = Vec::new();
    let mut put_again: Vec<(String, Option<StepId>)> = Vec::new();
    let mut taken: Vec<RefId> = task.referred.iter().map(|one| one.id).collect();
    for held in &task.referred {
        if ops.iter().any(|op| takes_off(op, held.id)) {
            continue;
        }
        let Some(target) = held.target.as_deref().and_then(&new_target) else {
            continue;
        };
        let moved = Reference {
            target: Some(target),
            notes: Vec::new(),
            ..held.clone()
        };
        let place = place_of(state, &moved);
        ops.extend(taken_off(state, task, held, by));
        let step = stands_on(task, held);
        let there = held_on(state, task, &place, step).is_some()
            || put_again.contains(&(place.clone(), step));
        if !there {
            let id = match taken.contains(&id_of(&place)) {
                true => Ulid::generate(),
                false => id_of(&place),
            };
            taken.push(id);
            put_again.push((place, step));
            let now = Reference { id, ..moved };
            ops.extend(backed(state, task.id, Refer::again(&now), &now));
        }
    }
    ops
}

fn standing(state: &State, id: TaskId) -> Result<&Task, Refused> {
    let task = state.tasks.get(&id).ok_or(Refused::NoTask)?;
    match task.put_away() {
        true => Err(Refused::PutAway),
        false => Ok(task),
    }
}

fn has_step(task: &Task, step: Option<StepId>) -> Result<(), Refused> {
    match step {
        Some(step) if task.step(step).is_none() => Err(Refused::NoStep),
        _ => Ok(()),
    }
}

fn held(task: &Task, reference: RefId) -> Result<&Reference, Refused> {
    task.referred
        .iter()
        .find(|one| one.id == reference)
        .ok_or(Refused::NoReference)
}

fn held_at<'a>(state: &State, task: &'a Task, place: &str) -> Option<&'a Reference> {
    task.referred
        .iter()
        .find(|one| place_of(state, one) == place)
}

fn held_on<'a>(
    state: &State,
    task: &'a Task,
    place: &str,
    step: Option<StepId>,
) -> Option<&'a Reference> {
    task.referred
        .iter()
        .find(|one| stands_on(task, one) == step && place_of(state, one) == place)
}

fn recorded_at(task: &Task, place: &str) -> Option<RecordId> {
    task.records
        .iter()
        .find(|one| place_of_record(one) == place)
        .map(|one| one.id)
}

// One renamed since keeps its id, so what it was called first may be free again while its id is not.
fn free_id(task: &Task, place: &str) -> RefId {
    let id = id_of(place);
    match task.referred.iter().any(|one| one.id == id) {
        true => Ulid::generate(),
        false => id,
    }
}

fn aimed(state: &State, own: TaskId, target: Option<&str>) -> Result<Option<Aim>, Refused> {
    let Some(target) = target else {
        return Ok(None);
    };
    let aim = Aim::at(state, target);
    match &aim {
        Aim::Odd(_) => Err(Refused::NotATarget),
        Aim::Web(url) if !record_link::keepable(url) => Err(Refused::NotATarget),
        Aim::Task(id) if *id == own => Err(Refused::Itself),
        Aim::Task(id) if !state.tasks.contains_key(id) => Err(Refused::NoTarget),
        Aim::Doc { file, .. } if !state.docs.values().any(|kept| kept.file == *file) => {
            Err(Refused::NoTarget)
        }
        _ => Ok(Some(aim)),
    }
}

fn read_kind(asked: &Asked, aim: Option<&Aim>) -> Result<RefKind, Refused> {
    let read = match (aim, asked) {
        (Some(aim), _) => aim.kind(),
        (
            None,
            Asked {
                session: Some(_), ..
            },
        ) => RefKind::Session,
        (
            None,
            Asked {
                commit: Some(_), ..
            },
        ) => RefKind::Commit,
        (
            None,
            Asked {
                branch: Some(_), ..
            },
        ) => RefKind::Branch,
        (None, Asked { title: Some(_), .. }) => RefKind::Other,
        (None, _) => return Err(Refused::Nothing),
    };
    Ok(asked.kind.unwrap_or(read))
}

fn says_nothing(one: &Reference) -> bool {
    [&one.session, &one.commit, &one.branch, &one.title]
        .into_iter()
        .all(Option::is_none)
}

fn cleaned(asked: Asked) -> Result<Asked, Refused> {
    let fit = |said: Option<String>, clean: fn(&str) -> Option<String>, why: Refused| match said {
        Some(said) => clean(&said).map(Some).ok_or(why),
        None => Ok(None),
    };
    let title = asked
        .title
        .map(|said| said.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|said| !said.is_empty());
    if title
        .as_ref()
        .is_some_and(|said| said.chars().count() > TITLE_AT_MOST)
    {
        return Err(Refused::NotATitle);
    }
    let agent = fit(asked.agent, agent_named, Refused::NotAnAgent)?;
    if let Some(said) = &asked.session {
        let client = agent.as_deref().ok_or(Refused::NotAnAgent)?;
        SessionId::read(client, said).ok_or(Refused::NotASession)?;
    }
    Ok(Asked {
        title,
        repo: fit(asked.repo, record_link::repo_named, Refused::NotARepo)?,
        branch: fit(asked.branch, branch_named, Refused::NotABranch)?,
        commit: fit(asked.commit, commit_named, Refused::NotACommit)?,
        agent,
        computer: match asked.computer {
            Some(said) => Some(machine_named(said).ok_or(Refused::NotAComputer)?),
            None => None,
        },
        ..asked
    })
}

// What git itself refuses in a branch is what would let a folder pass for one.
pub(crate) fn branch_named(said: &str) -> Option<String> {
    let said = said.trim();
    let fits = !said.is_empty()
        && said.len() <= 255
        && !said.starts_with(['/', '-', '.'])
        && !said.ends_with(['/', '.'])
        && !said.contains("..")
        && !said.contains("//")
        && !said
            .chars()
            .any(|one| one.is_whitespace() || one.is_control() || "\\:~^?*[".contains(one));
    fits.then(|| said.to_string())
}

fn commit_named(said: &str) -> Option<String> {
    let said = said.trim().to_ascii_lowercase();
    record_link::is_full_commit(&said).then_some(said)
}

fn agent_named(said: &str) -> Option<String> {
    let said = said.trim();
    let fits = (1..=80).contains(&said.len())
        && said.starts_with(|one: char| one.is_ascii_alphanumeric())
        && said
            .chars()
            .all(|one| one.is_ascii_alphanumeric() || " ._-".contains(one));
    fits.then(|| said.to_string())
}

fn machine_named(said: DeviceId) -> Option<DeviceId> {
    let fits = (1..=80).contains(&said.0.len())
        && said
            .0
            .bytes()
            .all(|one| one.is_ascii_alphanumeric() || matches!(one, b'_' | b'-'));
    fits.then_some(said)
}

fn target_kept(said: &str) -> Option<String> {
    let said = said.trim();
    if let Some(at) = crate::attach::canonical(said) {
        return Some(at);
    }
    match record_link::is_web(said) {
        true => Some(record_link::without_someone(said)),
        false => said.starts_with("tisty:").then(|| said.to_string()),
    }
}

/// Judged here and not by whoever wrote it, so every computer keeps the same and none keeps a
/// folder. A session's id stays as it came: it is only handed on once it reads as one.
pub(crate) fn applied(task: &mut Task, event: &Event, d: &Refer) {
    let held = task.referred.iter().position(|one| one.id == d.reference);
    if d.gone {
        if let Some(at) = held.filter(|at| task.referred[*at].again <= d.seen) {
            task.referred.remove(at);
        }
        return;
    }
    let at = match held {
        Some(at) => {
            let one = &mut task.referred[at];
            if d.new {
                one.again = one.again.max(Some(event.timestamp));
                // Said whole in case it was gone: what is written of the one here stays.
                if d.at.is_some() {
                    if d.at != Some(one.at) || d.by.as_ref() != Some(&one.by) {
                        lacking(one, d);
                    }
                    noted(task, at, d);
                    return;
                }
            }
            at
        }
        None if d.new => {
            let put = d.at.unwrap_or(event.timestamp);
            // Put back or pointed elsewhere, it stands where it stood.
            let spot = task.referred.partition_point(|one| one.at <= put);
            let fresh = Reference {
                id: d.reference,
                step: None,
                kind: RefKind::Other.name().to_string(),
                target: None,
                title: None,
                repo: None,
                branch: None,
                commit: None,
                agent: None,
                session: None,
                computer: None,
                notes: Vec::new(),
                at: put,
                by: d.by.clone().unwrap_or_else(|| event.device.clone()),
                via: match d.by {
                    Some(_) => d.via.clone(),
                    None => event.via.clone(),
                },
                again: None,
            };
            task.referred.insert(spot, fresh);
            spot
        }
        None => return,
    };
    noted(task, at, d);
    let one = &mut task.referred[at];
    if let Some(step) = d.step {
        one.step = step;
    }
    if let Some(kind) = &d.kind {
        one.kind = kind.clone();
    }
    if one.target.is_none() {
        one.target = d.target.as_deref().and_then(target_kept);
    }
    let clean = |into: &mut Option<String>,
                 said: &Option<Option<String>>,
                 fit: fn(&str) -> Option<String>| {
        if let Some(said) = said {
            *into = said.as_deref().and_then(fit);
        }
    };
    let as_it_came = |said: &str| Some(said.to_string());
    clean(&mut one.title, &d.title, as_it_came);
    clean(&mut one.repo, &d.repo, record_link::repo_named);
    clean(&mut one.branch, &d.branch, branch_named);
    clean(&mut one.commit, &d.commit, commit_named);
    clean(&mut one.agent, &d.agent, agent_named);
    clean(&mut one.session, &d.session, as_it_came);
    if let Some(computer) = &d.computer {
        one.computer = computer.clone().and_then(machine_named);
    }
}

// Put by another hand meanwhile, it takes only what that hand did not say.
fn lacking(one: &mut Reference, d: &Refer) {
    let fill = |into: &mut Option<String>,
                said: &Option<Option<String>>,
                fit: fn(&str) -> Option<String>| {
        if into.is_none() {
            *into = said.as_ref().and_then(|said| fit(said.as_deref()?));
        }
    };
    let as_it_came = |said: &str| Some(said.to_string());
    fill(&mut one.title, &d.title, as_it_came);
    fill(&mut one.repo, &d.repo, record_link::repo_named);
    fill(&mut one.branch, &d.branch, branch_named);
    fill(&mut one.commit, &d.commit, commit_named);
    fill(&mut one.agent, &d.agent, agent_named);
    fill(&mut one.session, &d.session, as_it_came);
    if one.computer.is_none() {
        one.computer = d.computer.clone().flatten().and_then(machine_named);
    }
    one.step = one.step.or(d.step.flatten());
}

// Only a note still to come: one already in the journal is somebody's, and stays in sight.
fn noted(task: &mut Task, at: usize, d: &Refer) {
    let mut notes = d.notes.clone();
    notes.retain(|note| task.entry(*note).is_none_or(|entry| entry.backing));
    let one = &mut task.referred[at];
    notes.retain(|note| !one.notes.contains(note));
    one.notes.extend(notes);
}

/// What puts back what `d` changed on this task.
pub(crate) fn undone(before: &Task, d: &Refer) -> Refer {
    let was = before.referred.iter().find(|one| one.id == d.reference);
    match was {
        None if d.new && !d.gone => Refer::off(d.reference),
        None => Refer::to(d.reference),
        Some(was) if d.gone => Refer::again(was),
        Some(was) => Refer {
            step: d.step.map(|_| was.step),
            kind: d.kind.as_ref().map(|_| was.kind.clone()),
            title: d.title.as_ref().map(|_| was.title.clone()),
            repo: d.repo.as_ref().map(|_| was.repo.clone()),
            branch: d.branch.as_ref().map(|_| was.branch.clone()),
            commit: d.commit.as_ref().map(|_| was.commit.clone()),
            agent: d.agent.as_ref().map(|_| was.agent.clone()),
            session: d.session.as_ref().map(|_| was.session.clone()),
            computer: d.computer.as_ref().map(|_| was.computer.clone()),
            ..Refer::to(d.reference)
        },
    }
}

fn only_what_it_says(said: Refer) -> Refer {
    Refer {
        step: said.step.filter(Option::is_some),
        title: said.title.filter(Option::is_some),
        repo: said.repo.filter(Option::is_some),
        branch: said.branch.filter(Option::is_some),
        commit: said.commit.filter(Option::is_some),
        agent: said.agent.filter(Option::is_some),
        session: said.session.filter(Option::is_some),
        computer: said.computer.filter(Option::is_some),
        ..said
    }
}

// The reference goes first, so the note that follows is known for what it is wherever it is read.
fn backed(state: &State, task: TaskId, said: Refer, one: &Reference) -> Vec<Op> {
    let Some(body) = one
        .target
        .as_deref()
        .and_then(|target| linking(target, label_of(state, one).as_deref()))
    else {
        return vec![Op::TaskRef {
            id: task,
            d: Refer {
                notes: Vec::new(),
                ..said
            },
        }];
    };
    let entry = Ulid::generate();
    let zone = TimeZone::system().iana_name().map(str::to_string);
    vec![
        Op::TaskRef {
            id: task,
            d: Refer {
                notes: vec![entry],
                ..said
            },
        },
        Op::TaskLog {
            id: task,
            d: LogAdd::new(entry, body).in_zone(zone),
        },
    ]
}

fn label_of(state: &State, one: &Reference) -> Option<String> {
    one.title
        .clone()
        .or_else(|| Aim::at(state, one.target.as_deref()?).title(state))
}

// Asking for one is wanting it here: said whole after what changed, with a note of its own, it outlives a removal
// that had not seen it.
fn asked_again(
    state: &State,
    task: &Task,
    held: &Reference,
    now: &Reference,
    by: &DeviceId,
) -> Vec<Op> {
    let mut ops = patched(state, task, held, now, by);
    if !ops.is_empty() {
        ops.extend(backed(state, task.id, Refer::again(now), now));
    }
    ops
}

fn patched(
    state: &State,
    task: &Task,
    held: &Reference,
    now: &Reference,
    by: &DeviceId,
) -> Vec<Op> {
    let moved = |was: &Option<String>, now: &Option<String>| (was != now).then(|| now.clone());
    let d = Refer {
        step: (held.step != now.step).then_some(now.step),
        kind: (held.kind != now.kind).then(|| now.kind.clone()),
        title: moved(&held.title, &now.title),
        repo: moved(&held.repo, &now.repo),
        branch: moved(&held.branch, &now.branch),
        commit: moved(&held.commit, &now.commit),
        computer: (held.computer != now.computer).then(|| now.computer.clone()),
        ..Refer::to(held.id)
    };
    if d == Refer::to(held.id) {
        return Vec::new();
    }
    let renamed = d.title.is_some();
    let elsewhere = d.step.is_some() || place_of(state, held) != place_of(state, now);
    let mut ops = vec![Op::TaskRef { id: task.id, d }];
    if elsewhere {
        ops.extend(off_where(state, task, held).filter(|op| !takes_off(op, held.id)));
    }
    let body = now
        .target
        .as_deref()
        .and_then(|target| linking(target, label_of(state, now).as_deref()));
    if let Some(body) = body.filter(|_| renamed) {
        ops.extend(
            backing(state, task, held)
                .filter(|entry| entry.body != body)
                .map(|entry| rewritten(task.id, entry, &body))
                .filter(|op| may(state, by, op)),
        );
    }
    ops
}

fn taken_off(state: &State, task: &Task, held: &Reference, by: &DeviceId) -> Vec<Op> {
    let mut ops: Vec<Op> = off_where(state, task, held).collect();
    let of_one_that_stays = |note: &LogEntry| {
        task.referred
            .iter()
            .filter(|one| !ops.iter().any(|op| takes_off(op, one.id)))
            .any(|one| one.notes.contains(&note.id))
    };
    let notes = backing(state, task, held).filter(|note| !of_one_that_stays(note));
    let emptied: Vec<Op> = notes
        .filter_map(|entry| {
            ["", TAKEN_OFF]
                .into_iter()
                .map(|body| rewritten(task.id, entry, body))
                .find(|op| may(state, by, op))
        })
        .collect();
    ops.extend(emptied);
    ops
}

// Two computers apart can leave two at one place of one step: only one is listed, and the other would show once it goes.
fn off_where<'a>(
    state: &'a State,
    task: &'a Task,
    held: &'a Reference,
) -> impl Iterator<Item = Op> + 'a {
    let place = place_of(state, held);
    let step = stands_on(task, held);
    task.referred
        .iter()
        .rev()
        .filter(move |one| stands_on(task, one) == step && place_of(state, one) == place)
        .map(|one| Op::TaskRef {
            id: task.id,
            d: Refer {
                seen: one.again,
                ..Refer::off(one.id)
            },
        })
}

fn takes_off(op: &Op, reference: RefId) -> bool {
    matches!(op, Op::TaskRef { d, .. } if d.gone && d.reference == reference)
}

// The door is an assistant's: nothing a person writes waits on it.
fn may(state: &State, by: &DeviceId, op: &Op) -> bool {
    !state.assistants.contains(by) || state.door_lets(by, op)
}

fn rewritten(task: TaskId, entry: &LogEntry, body: &str) -> Op {
    Op::TaskLogEdit {
        id: task,
        d: LogEdit {
            entry: entry.id,
            body: body.to_string(),
        },
    }
}

// Looked for by what they link to as well: two computers apart may each have written one.
fn backing<'a>(
    state: &'a State,
    task: &'a Task,
    held: &'a Reference,
) -> impl Iterator<Item = &'a LogEntry> {
    let place = place_of(state, held);
    task.log
        .iter()
        .filter(|entry| entry.backing)
        .filter(move |entry| {
            the_link_in(&entry.body).is_some_and(|target| Aim::at(state, &target).place() == place)
        })
}

/// The one link a note is written for, when it is all the note says.
fn the_link_in(body: &str) -> Option<String> {
    let body = body.trim();
    let mut found = tisty_markdown::refs::extract(body).into_iter();
    let (Some(one), None) = (found.next(), found.next()) else {
        return None;
    };
    let label = one.label.unwrap_or_default();
    ways(&one.target, &label)
        .iter()
        .any(|way| way == body)
        .then_some(one.target)
}

/// Whether a note's words still are only what a reference's note carries.
pub(crate) fn only_backs(body: &str) -> bool {
    let body = body.trim();
    body.is_empty() || body == TAKEN_OFF || the_link_in(body).is_some()
}

fn ways(target: &str, words: &str) -> [String; 3] {
    [
        format!("<{target}>"),
        format!("[{words}]({target})"),
        format!("[{words}](<{target}>)"),
    ]
}

/// A link that reads back as this very target, however odd its characters.
fn linking(target: &str, label: Option<&str>) -> Option<String> {
    let words = labelled(label.unwrap_or(target));
    ways(target, &words)
        .into_iter()
        .skip(usize::from(label.is_some()))
        .find(|body| the_link_in(body).as_deref() == Some(target))
}

#[cfg(test)]
#[path = "referring_test.rs"]
mod tests;
