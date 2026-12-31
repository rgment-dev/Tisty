use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use jiff::Timestamp;
use tisty_markdown::refs::{DOC, TASK, addressed, unescaped};

use crate::event::DeviceId;
use crate::link_kind::{Recognised, recognise};
use crate::model::{
    Kept, Record, RecordKind, RecordStage, RefId, RefKind, Reference, SessionId, StepId, Task,
    TaskId,
};
use crate::record_link;
use crate::refs::{Kind, Ref};
use crate::state::State;

pub use crate::referring::{Asked, Change, Placed, Refused, carry, change, put, remove, repointed};

/// Where an entry of the one list comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Record,
    Reference,
    /// A link only written in the task's words, with the id it would have as a reference.
    Link,
}

/// One thing a task or a step points at, once whatever ways it was written. What nobody said of it
/// is read from its address: its commit may then be a short one.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Gathered {
    pub id: RefId,
    pub from: Origin,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<StepId>,
    pub kind: RefKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<SessionId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub computer: Option<DeviceId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record: Option<RecordKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<RecordStage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<DeviceId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
}

/// How many references of each kind a part holds.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PartCount {
    pub part: TaskId,
    pub kinds: BTreeMap<RefKind, usize>,
}

/// Everything a task points at, each destination once: a record outranks a reference, and a
/// reference a link written in the words. Only two computers apart can leave one destination on two
/// steps, and then each step lists its own. With `docs`, the task's page and its steps' are read too.
pub fn gathered(state: &State, docs: Option<&Path>, task: &Task) -> Vec<Gathered> {
    let mut all: Vec<Gathered> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for one in &task.records {
        seen.entry(place_of_record(one)).or_insert(all.len());
        all.push(of_record(task, one));
    }
    let recorded = all.len();
    let mut stood: HashSet<(String, Option<StepId>)> = HashSet::new();
    for one in &task.referred {
        let place = place_of(state, one);
        let kept_as_record = seen.get(&place).is_some_and(|at| *at < recorded);
        if !kept_as_record && stood.insert((place.clone(), stands_on(task, one))) {
            seen.entry(place).or_insert(all.len());
            all.push(of_reference(state, task, one));
        }
    }
    let mut on: HashMap<usize, Vec<Option<StepId>>> = HashMap::new();
    for (step, link) in written(state, docs, task) {
        let aim = Aim::of(state, &link);
        if matches!(aim, Aim::Task(id) if id == task.id) {
            continue;
        }
        let place = aim.place();
        let at = match seen.get(&place) {
            Some(at) if all[*at].from != Origin::Link => continue,
            Some(at) => *at,
            None => {
                seen.insert(place.clone(), all.len());
                all.push(of_link(state, &aim, &place, link));
                all.len() - 1
            }
        };
        on.entry(at).or_default().push(step);
    }
    for (at, steps) in on {
        all[at].step = the_one_step(task, &steps);
    }
    all
}

pub fn on_step(all: &[Gathered], step: StepId) -> impl Iterator<Item = &Gathered> {
    all.iter().filter(move |one| one.step == Some(step))
}

/// What each part of a whole holds, counted as opening the part lists it: what is pending points at
/// nothing, so it counts for none. The whole keeps no copies.
pub fn by_part(state: &State, docs: Option<&Path>, whole: TaskId) -> Vec<PartCount> {
    crate::mother::parts_of(state, whole)
        .into_iter()
        .map(|part| {
            let mut kinds = BTreeMap::new();
            let pending = |one: &Gathered| one.record == Some(RecordKind::Pending);
            for one in gathered(state, docs, part)
                .iter()
                .filter(|one| !pending(one))
            {
                *kinds.entry(one.kind).or_default() += 1;
            }
            PartCount {
                part: part.id,
                kinds,
            }
        })
        .collect()
}

// Written on one step it is that step's, said on the task besides or not; written on two, the task's.
fn the_one_step(task: &Task, steps: &[Option<StepId>]) -> Option<StepId> {
    let mut found = steps
        .iter()
        .flatten()
        .copied()
        .filter(|one| task.step(*one).is_some());
    let first = found.next()?;
    found.all(|one| one == first).then_some(first)
}

fn written(state: &State, docs: Option<&Path>, task: &Task) -> Vec<(Option<StepId>, Ref)> {
    let mut all = Vec::new();
    let mut read = |step: Option<StepId>, body: &str| {
        all.extend(links_in(body).map(|one| (step, one)));
    };
    if let Some(body) = &task.description {
        read(None, body);
    }
    for entry in task.journal() {
        read(entry.step, &entry.body);
    }
    for step in &task.steps {
        read(Some(step.id), &step.text);
    }
    if let Some(docs) = docs {
        let pages = crate::task_docs::of(state, crate::task_docs::owner(state, task.id))
            .into_iter()
            .chain(crate::task_docs::step_pages_of(state, task.id));
        // A page carries a card for each part made from it, and the parts are listed apart.
        let of_a_part = |link: &Ref| match Aim::of(state, link) {
            Aim::Task(id) => state
                .tasks
                .get(&id)
                .is_some_and(|one| one.part_of == Some(task.id)),
            _ => false,
        };
        for kept in pages {
            if let Ok(body) = crate::docs::read(docs, &kept.file) {
                all.extend(
                    links_in(&body)
                        .filter(|one| !of_a_part(one))
                        .map(|one| (kept.step_of, one)),
                );
            }
        }
    }
    all
}

fn links_in(body: &str) -> impl Iterator<Item = Ref> {
    crate::refs::extract(body)
        .into_iter()
        .filter(|one| !one.target.starts_with('#'))
}

/// What some links point at, each destination once, as it would be read from a task that wrote them.
pub(crate) fn linked_in(state: &State, links: impl IntoIterator<Item = Ref>) -> Vec<Gathered> {
    let mut seen: HashSet<String> = HashSet::new();
    links
        .into_iter()
        .filter(|one| !one.target.starts_with('#'))
        .filter_map(|link| {
            let aim = Aim::of(state, &link);
            let place = aim.place();
            seen.insert(place.clone())
                .then(|| of_link(state, &aim, &place, link))
        })
        .collect()
}

/// What a target names, however it was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Aim {
    Doc { id: String, file: String },
    Task(TaskId),
    File(String),
    Web(String),
    Odd(String),
}

impl Aim {
    fn of(state: &State, link: &Ref) -> Self {
        match link.kind {
            Kind::Link => Self::at(state, &link.target),
            Kind::Doc => match named(state, &link.target) {
                Some(kept) => Self::kept(kept),
                None => Self::Odd(link.target.clone()),
            },
        }
    }

    pub fn at(state: &State, target: &str) -> Self {
        let target = target.trim();
        let (task, said) = match addressed(target) {
            Some(found) => found,
            None => match (target.strip_prefix(DOC), target.strip_prefix(TASK)) {
                (Some(said), _) => (false, before_heading(said)),
                (None, Some(said)) => (true, before_heading(said)),
                (None, None) => {
                    return match crate::attach::canonical(target) {
                        Some(at) => Self::File(at),
                        None if record_link::is_web(target) => {
                            Self::Web(record_link::without_someone(target))
                        }
                        None => Self::Odd(target.to_string()),
                    };
                }
            },
        };
        match (task, said.parse::<TaskId>()) {
            (true, Ok(id)) => Self::Task(id),
            (true, Err(_)) => Self::Odd(target.to_string()),
            (false, _) => match named(state, said) {
                Some(kept) => Self::kept(kept),
                None => Self::Doc {
                    id: said.to_string(),
                    file: said.to_string(),
                },
            },
        }
    }

    fn kept(kept: &Kept) -> Self {
        Self::Doc {
            id: kept.id.to_string(),
            file: kept.file.clone(),
        }
    }

    pub fn target(&self) -> String {
        match self {
            Self::Doc { file, .. } => format!("{DOC}{file}"),
            Self::Task(id) => format!("{TASK}{id}"),
            Self::File(at) | Self::Web(at) | Self::Odd(at) => at.clone(),
        }
    }

    pub fn kind(&self) -> RefKind {
        match self {
            Self::Doc { .. } => RefKind::Doc,
            Self::Task(_) => RefKind::Task,
            Self::File(_) => RefKind::File,
            Self::Web(url) => web_kind(url),
            Self::Odd(_) => RefKind::Other,
        }
    }

    /// Its name as it is now, for what Tisty itself holds.
    pub fn title(&self, state: &State) -> Option<String> {
        let title = match self {
            Self::Doc { file, .. } => named(state, file)?.title.clone()?,
            Self::Task(id) => state.tasks.get(id)?.title.clone(),
            _ => return None,
        };
        (!title.trim().is_empty()).then_some(title)
    }

    fn recognised(&self) -> Option<Recognised> {
        match self {
            Self::Web(url) => Some(on_the_web(url)),
            _ => None,
        }
    }

    pub fn place(&self) -> String {
        match self {
            Self::Doc { id, .. } => format!("doc {id}"),
            Self::Task(id) => format!("task {id}"),
            Self::File(at) => format!("file {at}"),
            Self::Web(url) => web_place(url),
            Self::Odd(said) => format!("odd {said}"),
        }
    }
}

fn before_heading(said: &str) -> &str {
    said.split('#').next().unwrap_or(said).trim()
}

// A document is named by its id or by its file, depending on who wrote the link.
fn named<'a>(state: &'a State, said: &str) -> Option<&'a Kept> {
    said.parse()
        .ok()
        .and_then(|id| state.docs.get(&id))
        .or_else(|| state.docs.values().find(|kept| kept.file == said))
}

fn web_kind(url: &str) -> RefKind {
    RefKind::read(on_the_web(url).kind)
}

fn on_the_web(url: &str) -> Recognised {
    let seen = recognise(url, None);
    commit_within(url)
        .map(|sha| recognise(sha, seen.repo.as_deref()))
        .filter(|one| one.commit.is_some())
        .unwrap_or(seen)
}

// A link to one comment is a place of its own, not the pull request or the issue it hangs from.
fn numbered(url: &str) -> Option<(bool, String, u64)> {
    if url.contains('#') || commit_within(url).is_some() {
        return None;
    }
    let seen = recognise(url, None);
    let pulled = match RefKind::read(seen.kind) {
        RefKind::Pr => true,
        RefKind::Issue => false,
        _ => return None,
    };
    Some((pulled, seen.repo?, seen.number?))
}

// The one commit a page of a pull request shows, such as `/pull/12/commits/<hash>`.
fn commit_within(url: &str) -> Option<&str> {
    record_link::pull_number(url)?;
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let hash = |one: &&str| one.len() >= 7 && one.bytes().all(|byte| byte.is_ascii_hexdigit());
    let parts: Vec<&str> = path.split(['/', '#']).collect();
    parts
        .windows(2)
        .filter(|pair| matches!(pair[0], "commits" | "changes"))
        .map(|pair| pair[1])
        .chain(
            query
                .split(['&', '#'])
                .filter_map(|one| one.strip_prefix("commit_id=")),
        )
        .find(hash)
}

fn web_place(url: &str) -> String {
    if let Some((pulled, repo, number)) = numbered(url) {
        return format!("{} {repo} {number}", if pulled { "pull" } else { "issue" });
    }
    let (scheme, rest) = url.split_once("://").unwrap_or(("", url));
    let ends = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, after) = rest.split_at(ends);
    format!(
        "web {}://{}{}",
        scheme.to_ascii_lowercase(),
        host.to_ascii_lowercase(),
        after.trim_end_matches('/')
    )
}

/// The step it is on: the task itself once that step was taken out.
pub(crate) fn stands_on(task: &Task, one: &Reference) -> Option<StepId> {
    one.step.filter(|step| task.step(*step).is_some())
}

/// Whether an address holds what looks like a key, by its value or by its name. `put` takes out what
/// it can, so whoever asks is to be told: the link may be cut, or a key may still be in it.
pub fn holds_a_key(target: &str) -> bool {
    let bare = record_link::without_user(target.trim());
    let cut = record_link::is_web(&bare) && record_link::without_someone(&bare) != bare;
    cut || !crate::secrets_out::all_cut(&bare).dropped.is_empty()
}

/// Whether where it leads may be told outside Tisty: a page of the web with no key in it, a whole commit or a branch.
/// Judged again on the way out, as what another version or computer wrote was never held to it.
pub fn lets_out(one: &Reference) -> bool {
    match (&one.target, &one.commit, &one.branch) {
        (Some(target), ..) => record_link::keepable(target) && !holds_a_key(target),
        (None, Some(commit), _) => record_link::is_full_commit(commit),
        (None, None, Some(branch)) => {
            crate::referring::branch_named(branch).as_ref() == Some(branch) && !holds_a_key(branch)
        }
        (None, None, None) => true,
    }
}

/// The repository it says, only as the web names one and never as a folder.
pub fn repo_out(one: &Reference) -> Option<String> {
    let said = one.repo.as_deref()?;
    record_link::repo_named(said).filter(|repo| !repo.starts_with('.') && !holds_a_key(repo))
}

/// Where a reference leads, one text for every way of saying it.
pub(crate) fn place_of(state: &State, one: &Reference) -> String {
    if let Some(target) = &one.target {
        return Aim::at(state, target).place();
    }
    let said = |one: &Option<String>| one.clone().unwrap_or_default();
    match one {
        Reference {
            session: Some(session),
            ..
        } => format!("session {} {session}", said(&one.agent)),
        Reference {
            commit: Some(commit),
            ..
        } => format!("commit {} {commit}", said(&one.repo)),
        Reference {
            branch: Some(branch),
            ..
        } if one.kind() == RefKind::Worktree => {
            let computer = one.computer.as_ref().map_or("", |one| one.0.as_str());
            format!("worktree {computer} {} {branch}", said(&one.repo))
        }
        Reference {
            branch: Some(branch),
            ..
        } => place_of_branch(&said(&one.repo), branch),
        _ => format!("said {}", said(&one.title)),
    }
}

fn place_of_branch(repo: &str, branch: &str) -> String {
    format!("branch {repo} {branch}")
}

pub(crate) fn place_of_record(one: &Record) -> String {
    match (&one.url, &one.repo, &one.branch) {
        (Some(url), ..) => web_place(url),
        (None, Some(repo), Some(branch)) => place_of_branch(repo, branch),
        _ => format!("record {}", one.id),
    }
}

/// The same on every computer, and in every task: carried from one to another it stays the same.
pub(crate) fn id_of(place: &str) -> RefId {
    record_link::printed_id(&format!("ref {place}"))
}

fn of_record(task: &Task, one: &Record) -> Gathered {
    Gathered {
        id: one.id,
        from: Origin::Record,
        step: one.step.filter(|step| task.step(*step).is_some()),
        kind: match one.kind {
            _ if one.is_branch() => RefKind::Branch,
            RecordKind::Pr => RefKind::Pr,
            RecordKind::Issue => RefKind::Issue,
            RecordKind::Pending => RefKind::Other,
        },
        target: one.url.clone(),
        title: Some(one.title.clone()),
        repo: one.repo.clone(),
        branch: one.branch.clone(),
        commit: one.commit.clone(),
        agent: None,
        session: None,
        computer: None,
        record: Some(one.kind),
        stage: Some(one.stage),
        at: Some(one.at),
        by: Some(one.by.clone()),
        via: one.via.clone(),
    }
}

fn of_reference(state: &State, task: &Task, one: &Reference) -> Gathered {
    let aim = one.target.as_deref().map(|target| Aim::at(state, target));
    let now = aim.as_ref().and_then(|aim| aim.title(state));
    let seen = match (&aim, one.commit.as_ref().or(one.branch.as_ref())) {
        (Some(aim), _) => aim.recognised(),
        (None, Some(said)) if one.session.is_none() => Some(recognise(said, one.repo.as_deref())),
        _ => None,
    };
    let said = |own: &Option<String>, read: fn(&Recognised) -> &Option<String>| {
        own.clone().or_else(|| read(seen.as_ref()?).clone())
    };
    Gathered {
        id: one.id,
        from: Origin::Reference,
        step: stands_on(task, one),
        kind: one.kind(),
        target: one.target.clone(),
        title: now.or_else(|| said(&one.title, |seen| &seen.title)),
        repo: said(&one.repo, |seen| &seen.repo),
        branch: said(&one.branch, |seen| &seen.branch),
        commit: said(&one.commit, |seen| &seen.commit),
        agent: one.agent.clone(),
        session: one.session_id(),
        computer: one.computer.clone(),
        record: None,
        stage: None,
        at: Some(one.at),
        by: Some(one.by.clone()),
        via: one.via.clone(),
    }
}

fn of_link(state: &State, aim: &Aim, place: &str, link: Ref) -> Gathered {
    let label = link
        .label
        .map(|said| unescaped(&said))
        .filter(|said| !said.trim().is_empty() && *said != link.target);
    let seen = aim.recognised();
    let read = |one: fn(&Recognised) -> &Option<String>| one(seen.as_ref()?).clone();
    Gathered {
        id: id_of(place),
        from: Origin::Link,
        step: None,
        kind: aim.kind(),
        target: Some(aim.target()),
        title: aim
            .title(state)
            .or(label)
            .or_else(|| read(|seen| &seen.title)),
        repo: read(|seen| &seen.repo),
        branch: read(|seen| &seen.branch),
        commit: read(|seen| &seen.commit),
        agent: None,
        session: None,
        computer: None,
        record: None,
        stage: None,
        at: None,
        by: None,
        via: None,
    }
}

#[cfg(test)]
#[path = "references_test.rs"]
mod tests;
