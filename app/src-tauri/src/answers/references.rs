use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tisty_core::api::documents::{attach, docs};
use tisty_core::api::links::refs;
use tisty_core::api::mcp::{agent, resuming};
use tisty_core::api::tasks::references::{
    self as pointing, Asked, Change, Gathered, Origin, PartCount, Placed, RefId, RefKind,
    Reference, Refused, TITLE_AT_MOST, holds_a_key,
};
use tisty_core::api::tasks::{link_kind, record_link};
use tisty_core::event::{DeviceId, Refer};
use tisty_core::model::{Kept, StepId, Task, TaskId};
use tisty_core::{Op, State};

use crate::{Answer, Refusal, Session, finding, held};

/// Everything a task points at but its records, which its own page already lists with their stage.
#[derive(Debug, Serialize)]
pub struct References {
    own: Vec<Pointed>,
    parts: Vec<PartCount>,
    /// How each agent is called: those of the list, and those whose sessions can be resumed.
    agents: BTreeMap<String, String>,
}

#[derive(Debug, Serialize)]
pub struct Pointed {
    #[serde(flatten)]
    one: Gathered,
    #[serde(flatten)]
    now: Now,
    /// The name of the other computer that holds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    elsewhere: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    resume: Option<TakenUp>,
}

/// How what Tisty itself keeps stands right now.
#[derive(Debug, Default, Serialize)]
struct Now {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    away: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    gone: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    bytes: Option<u64>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct TakenUp {
    line: String,
    in_its_folder: bool,
}

/// What a person pasted or typed, with what they say it is.
#[derive(Debug, Default, Deserialize)]
pub struct Typed {
    text: String,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    agent: Option<String>,
}

/// What it would be if it were added, and why it would not.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Read {
    kind: RefKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    agent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    refused: Option<&'static str>,
}

/// What became of a key that an address had.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum KeySeen {
    Cut,
    Left,
}

/// What the person is told once it is kept.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Told {
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<KeySeen>,
    /// Another step already had it, so it is the task's now.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    raised: bool,
}

#[tauri::command(async)]
pub fn task_references(
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
) -> Answer<References> {
    let id = task_id(&id)?;
    let mut session = held(&session);
    session.reload()?;
    listed(&session, id)
}

#[tauri::command(async)]
pub fn task_reference_read(
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    step: Option<String>,
    typed: Typed,
) -> Answer<Read> {
    let (id, step) = (task_id(&id)?, step_id(step)?);
    read(&held(&session), id, step, &typed)
}

#[tauri::command]
pub fn task_reference_put(
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    step: Option<String>,
    typed: Typed,
) -> Answer<Told> {
    let (id, step) = (task_id(&id)?, step_id(step)?);
    let mut session = held(&session);
    session.reload()?;
    put(&mut session, id, step, &typed)
}

#[tauri::command]
pub fn task_reference_change(
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    reference: String,
    typed: Typed,
) -> Answer<Told> {
    let (id, reference) = (task_id(&id)?, named(&reference)?);
    let mut session = held(&session);
    session.reload()?;
    change(&mut session, id, reference, &typed)
}

#[tauri::command]
pub fn task_reference_move(
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    reference: String,
    to: String,
    step: Option<String>,
) -> Answer<()> {
    let (id, reference) = (task_id(&id)?, named(&reference)?);
    let (to, step) = (task_id(&to)?, step_id(step)?);
    let mut session = held(&session);
    session.reload()?;
    let by = session.config.device_id.clone();
    let ops = pointing::carry(&session.state, id, reference, to, step, &by).map_err(refused)?;
    kept(&mut session, ops)
}

#[tauri::command]
pub fn task_reference_remove(
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    reference: String,
) -> Answer<()> {
    let (id, reference) = (task_id(&id)?, named(&reference)?);
    let mut session = held(&session);
    session.reload()?;
    let by = session.config.device_id.clone();
    let ops = pointing::remove(&session.state, id, reference, &by).map_err(refused)?;
    kept(&mut session, ops)
}

pub(crate) fn listed(session: &Session, id: TaskId) -> Answer<References> {
    let task = task_of(&session.state, id)?;
    let papers = session.paths.docs();
    let mut own: Vec<Pointed> = pointing::gathered(&session.state, Some(&papers), task)
        .into_iter()
        .filter(|one| one.from != Origin::Record)
        .map(|one| pointed(session, &papers, one))
        .collect();
    own.sort_by_key(|one| one.one.kind);
    let parts = pointing::by_part(&session.state, Some(&papers), id)
        .into_iter()
        .filter(|one| !one.kinds.is_empty())
        .collect();
    let named = |one: &str| (one.to_string(), agent::client_named(one));
    let agents = resuming::clients()
        .map(named)
        .chain(
            own.iter()
                .filter_map(|one| one.one.agent.as_deref().map(named)),
        )
        .collect();
    Ok(References { own, parts, agents })
}

fn pointed(session: &Session, papers: &Path, one: Gathered) -> Pointed {
    let config = &session.config;
    let is_here = |on: &DeviceId| {
        *on == config.device_id || config.agent_id.as_ref().is_some_and(|me| me == on)
    };
    let here = one.computer.as_ref().is_some_and(is_here);
    let elsewhere = one
        .computer
        .as_ref()
        .filter(|on| !is_here(on))
        .map(|on| session.state.called(on));
    let resume = match (&one.agent, &one.session) {
        (Some(agent), Some(id)) if here => {
            resuming::resume(agent, id.as_str()).map(|way| TakenUp {
                line: way.line(),
                in_its_folder: way.in_its_folder,
            })
        }
        _ => None,
    };
    Pointed {
        now: one
            .target
            .as_deref()
            .map(|target| standing(session, papers, target))
            .unwrap_or_default(),
        elsewhere,
        resume,
        one,
    }
}

fn standing(session: &Session, papers: &Path, target: &str) -> Now {
    let state = &session.state;
    if let Some((file, _)) = refs::doc_aimed(target) {
        let held = doc_named(state, file);
        return Now {
            away: held.is_some_and(|doc| state.held_away(doc)),
            gone: held.is_none_or(|doc| docs::title_of(papers, &doc.file).is_none()),
            bytes: None,
        };
    }
    if target.starts_with(tisty_markdown::refs::TASK) {
        return Now {
            gone: task_aimed(target).is_none_or(|id| !state.tasks.contains_key(&id)),
            ..Now::default()
        };
    }
    if !attach::names_an_attachment(target) {
        return Now::default();
    }
    let away = session
        .carrier()
        .is_some_and(|carrier| carrier.frees_space())
        .then(|| state.kept.get(finding::plain(target)))
        .flatten()
        .map(|(_, bytes)| *bytes);
    let shared = session.shared_now();
    let bytes = finding::weight_of(target, session.paths.data(), shared.as_deref(), away);
    Now {
        gone: bytes.is_none(),
        bytes,
        ..Now::default()
    }
}

/// The title of now for a document or a task put anew with none, so the trail never tells it by an
/// address that only Tisty reads.
fn called_now(session: &Session, task: &Task, asked: &Asked, placed: &Placed) -> Option<String> {
    let Placed::Put { reference, ops, .. } = placed else {
        return None;
    };
    let is_held = task.referred.iter().any(|one| one.id == *reference);
    if asked.title.is_some() || is_held {
        return None;
    }
    let title = title_now(session, said_in(ops)?.target.as_deref()?)?;
    Some(title.chars().take(TITLE_AT_MOST).collect())
}

fn title_now(session: &Session, target: &str) -> Option<String> {
    let state = &session.state;
    if let Some((file, _)) = refs::doc_aimed(target) {
        let doc = doc_named(state, file)?;
        return docs::title_of(&session.paths.docs(), &doc.file).filter(|one| !one.is_empty());
    }
    Some(state.tasks.get(&task_aimed(target)?)?.title.clone())
}

fn doc_named<'a>(state: &'a State, said: &str) -> Option<&'a Kept> {
    state
        .docs
        .values()
        .find(|doc| doc.file == said || doc.id.to_string() == said)
}

fn task_aimed(target: &str) -> Option<TaskId> {
    let said = target.strip_prefix(tisty_markdown::refs::TASK)?;
    said.split('#').next()?.trim().parse().ok()
}

/// Asks the core what adding it would do, and leaves it undone: one set of rules says yes or no.
pub(crate) fn read(
    session: &Session,
    id: TaskId,
    step: Option<StepId>,
    typed: &Typed,
) -> Answer<Read> {
    task_of(&session.state, id)?;
    let here = &session.config.device_id;
    let seen = link_kind::recognise(typed.text.trim(), None);
    let mut told = Read {
        kind: typed.kind().unwrap_or_else(|| RefKind::read(seen.kind)),
        title: seen.title,
        agent: None,
        refused: None,
    };
    let asked = match typed.asked(step, here) {
        Ok(asked) => asked,
        Err(why) => {
            told.refused = Some(why);
            return Ok(told);
        }
    };
    told.agent = resuming::read(typed.text.trim()).map(|(agent, _)| agent.to_string());
    match pointing::put(&session.state, id, asked, here) {
        Err(why) => told.refused = Some(code(why)),
        Ok(Placed::Recorded(_)) => told.refused = Some("referRecorded"),
        Ok(Placed::Put { ops, .. }) => match said_in(&ops) {
            Some(said) => {
                if let Some(kind) = &said.kind {
                    told.kind = RefKind::read(kind);
                }
            }
            None => told.refused = Some("referAlready"),
        },
    }
    Ok(told)
}

pub(crate) fn put(
    session: &mut Session,
    id: TaskId,
    step: Option<StepId>,
    typed: &Typed,
) -> Answer<Told> {
    let by = session.config.device_id.clone();
    let mut asked = typed.asked(step, &by).map_err(Refusal::of)?;
    let said = asked.target.clone();
    let mut placed = pointing::put(&session.state, id, asked.clone(), &by).map_err(refused)?;
    let task = task_of(&session.state, id)?;
    if let Some(title) = called_now(session, task, &asked, &placed) {
        asked.title = Some(title);
        placed = pointing::put(&session.state, id, asked, &by).map_err(refused)?;
    }
    match placed {
        Placed::Recorded(_) => Err(Refusal::of("referRecorded")),
        Placed::Put { ops, .. } if ops.is_empty() => Err(Refusal::of("referAlready")),
        Placed::Put {
            reference,
            ops,
            step: on,
        } => {
            let was_on_a_step =
                reference_of(session, id, reference)?.is_some_and(|one| one.step.is_some());
            kept(session, ops)?;
            let held = reference_of(session, id, reference)?;
            Ok(Told {
                key: key_in(said.as_deref(), held.and_then(|one| one.target.as_deref())),
                raised: was_on_a_step && step.is_some() && on.is_none(),
            })
        }
    }
}

fn reference_of(session: &Session, on: TaskId, id: RefId) -> Answer<Option<&Reference>> {
    let task = task_of(&session.state, on)?;
    Ok(task.referred.iter().find(|one| one.id == id))
}

pub(crate) fn change(
    session: &mut Session,
    id: TaskId,
    reference: RefId,
    typed: &Typed,
) -> Answer<Told> {
    let by = session.config.device_id.clone();
    let was = reference_of(session, id, reference)?.ok_or_else(|| Refusal::of("referGone"))?;
    let title = typed.title.as_deref().map(str::trim);
    let mut now = Change {
        kind: typed.kind(),
        title: title.map(|one| (!one.is_empty()).then(|| one.to_string())),
        ..Change::default()
    };
    let text = typed.text.trim();
    if !text.is_empty() {
        // The same place in other words: an address stays one, and so does a branch or a commit.
        match (&was.target, &was.commit, &was.branch) {
            (Some(_), ..) => now.target = Some(text.to_string()),
            (None, Some(_), _) => now.commit = Some(Some(text.to_string())),
            (None, None, Some(_)) => now.branch = Some(Some(text.to_string())),
            (None, None, None) => {}
        }
    }
    let said = now.target.clone();
    let ops = pointing::change(&session.state, id, reference, now, &by).map_err(refused)?;
    let fresh = said_in(&ops).and_then(|one| one.target.as_deref());
    let key = key_in(said.as_deref(), fresh.or(was.target.as_deref()));
    kept(session, ops)?;
    Ok(Told { key, raised: false })
}

impl Typed {
    fn kind(&self) -> Option<RefKind> {
        self.kind.as_deref().map(RefKind::read)
    }

    fn asked(&self, step: Option<StepId>, here: &DeviceId) -> Result<Asked, &'static str> {
        let text = self.text.trim();
        if text.is_empty() {
            return Err("referNothing");
        }
        let said = |one: &Option<String>| {
            one.as_deref()
                .map(str::trim)
                .filter(|one| !one.is_empty())
                .map(str::to_string)
        };
        let kind = self.kind();
        let asked = Asked {
            step,
            kind,
            title: said(&self.title),
            ..Asked::default()
        };
        if let Some((agent, session)) = resuming::read(text) {
            return Ok(Asked {
                kind: None,
                agent: Some(agent.to_string()),
                session: Some(session.as_str().to_string()),
                computer: Some(here.clone()),
                ..asked
            });
        }
        let own = Some(text.to_string());
        if is_a_target(text) {
            return Ok(Asked {
                target: own,
                ..asked
            });
        }
        if is_a_path(text) {
            return Err("referAPath");
        }
        match kind {
            Some(RefKind::Session) => Ok(Asked {
                agent: said(&self.agent),
                session: own,
                computer: Some(here.clone()),
                ..asked
            }),
            Some(RefKind::Commit) => Ok(Asked {
                commit: own,
                ..asked
            }),
            None if record_link::is_full_commit(text) => Ok(Asked {
                commit: own,
                ..asked
            }),
            Some(RefKind::Branch) => Ok(Asked {
                branch: own,
                ..asked
            }),
            Some(RefKind::Worktree) => Ok(Asked {
                branch: own,
                computer: Some(here.clone()),
                ..asked
            }),
            Some(RefKind::Ticket | RefKind::Release | RefKind::Other) => Ok(Asked {
                title: Some(with_its_words(text, asked.title.as_deref())),
                ..asked
            }),
            _ => Err("referNotALink"),
        }
    }
}

/// What has no link is only a name, so its key stays in it beside the title.
fn with_its_words(words: &str, title: Option<&str>) -> String {
    match title {
        Some(title) if title.contains(words) => title.to_string(),
        Some(title) => format!("{words} · {title}"),
        None => words.to_string(),
    }
}

fn is_a_target(text: &str) -> bool {
    record_link::is_web(text)
        || text.starts_with("tisty:")
        || attach::names_an_attachment(text)
        || link_kind::recognise(text, None).kind == "doc"
}

/// A folder or a file of one computer, as any system writes it.
fn is_a_path(text: &str) -> bool {
    let bytes = text.as_bytes();
    let on_a_drive = bytes.len() > 2
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    on_a_drive
        || text.starts_with(['/', '~'])
        || text.starts_with("\\\\")
        || text.starts_with("file:")
}

/// Read from what was typed and from what was kept, as the core cuts what it can and no more.
fn key_in(said: Option<&str>, kept: Option<&str>) -> Option<KeySeen> {
    let said = said?;
    let had_a_password =
        url::Url::parse(said.trim()).is_ok_and(|address| address.password().is_some());
    if kept.is_some_and(holds_a_key) {
        Some(KeySeen::Left)
    } else {
        (had_a_password || holds_a_key(said)).then_some(KeySeen::Cut)
    }
}

/// The reference these ops put; one that takes another's place comes after it is taken off.
fn said_in(ops: &[Op]) -> Option<&Refer> {
    ops.iter().find_map(|op| match op {
        Op::TaskRef { d, .. } if !d.gone => Some(d),
        _ => None,
    })
}

fn kept(session: &mut Session, ops: Vec<Op>) -> Answer<()> {
    if !ops.is_empty() {
        session.commit_all(ops)?;
    }
    Ok(())
}

fn refused(why: Refused) -> Refusal {
    Refusal::of(code(why))
}

fn code(why: Refused) -> &'static str {
    match why {
        Refused::NoTask => "notATaskId",
        Refused::PutAway => "referPutAway",
        Refused::NoStep => "stepGone",
        Refused::NoReference => "referGone",
        Refused::Nothing => "referNothing",
        Refused::NotATarget | Refused::NotARepo => "referNotALink",
        Refused::NoTarget => "referNoTarget",
        Refused::Itself => "referItself",
        Refused::NotATitle => "referNotATitle",
        Refused::NotABranch => "referNotABranch",
        Refused::NotACommit => "referNotACommit",
        Refused::NotAnAgent | Refused::NotAComputer | Refused::NotASession => "referNotASession",
        Refused::Already(_) => "referAlready",
        Refused::Recorded(_) => "referRecorded",
    }
}

fn task_of(state: &State, id: TaskId) -> Answer<&Task> {
    state
        .tasks
        .get(&id)
        .ok_or_else(|| Refusal::of("notATaskId"))
}

fn task_id(said: &str) -> Answer<TaskId> {
    said.parse().map_err(|_| Refusal::of("notATaskId"))
}

fn step_id(said: Option<String>) -> Answer<Option<StepId>> {
    said.map(|one| one.parse().map_err(|_| Refusal::of("stepGone")))
        .transpose()
}

fn named(said: &str) -> Answer<RefId> {
    said.parse().map_err(|_| Refusal::of("referGone"))
}

#[cfg(test)]
#[path = "references_test.rs"]
mod tests;
