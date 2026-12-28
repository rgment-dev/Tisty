use std::sync::Mutex;

use tisty_core::witness::{self, Fact, channel};
use tisty_core::{Op, Task, TaskId};

use super::papers::writable;
use super::parts::{answered, task_id};
use crate::{Answer, Refusal, Session, blamed, caught, held, signing};
use tisty_core::api::documents::attach;
use tisty_core::api::documents::beside;
use tisty_core::api::documents::docs;
use tisty_core::api::documents::merge;
use tisty_core::api::tasks::paged;
use tisty_core::api::tasks::stages;
use tisty_core::api::tasks::task_docs;
use tisty_core::api::tasks::task_front;

#[derive(serde::Serialize)]
pub struct Opened {
    pub file: String,
    pub body: String,
    pub held: bool,
    /// Of the body the disk holds, before the task's own ticks are laid on it.
    pub print: String,
}

#[derive(serde::Serialize)]
pub struct Made {
    pub file: String,
    /// Empty when these words made no page: nothing may be written over the one there without reading it.
    pub print: String,
}

fn file_of(session: &Session, id: TaskId) -> Option<String> {
    let owner = task_docs::owner(&session.state, id);
    task_docs::of(&session.state, owner).map(|one| one.file.clone())
}

fn known(session: &Session, id: TaskId) -> Result<(), Refusal> {
    match session.state.tasks.contains_key(&id) {
        true => Ok(()),
        false => Err(Refusal::of("notATaskId")),
    }
}

fn open_task(session: &Session, id: TaskId) -> Answer<Task> {
    let task = answered(session, id)?;
    match task.is_open() {
        true => Ok(task),
        false => Err(Refusal::of("taskClosed")),
    }
}

#[tauri::command(async)]
pub fn task_doc_open(
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    turn: Option<super::turns::Turn>,
) -> Answer<Option<Opened>> {
    caught("task_doc_open", || opening(&session, id, turn))?
}

fn opening(
    session: &Mutex<Session>,
    id: String,
    turn: Option<super::turns::Turn>,
) -> Answer<Option<Opened>> {
    let id = task_id(&id)?;
    let file = {
        let session = held(session);
        let task = answered(&session, id)?;
        match file_of(&session, id) {
            Some(file) => file,
            // A task without a document reads as the one it would have, made only once it is written.
            None => {
                let template = match task.is_open() {
                    true => task_docs::template(&task, session.config.locale.as_deref()),
                    false => "",
                };
                return Ok(Some(Opened {
                    file: String::new(),
                    body: task_docs::opened(&session.state, id, template),
                    held: !task.is_open(),
                    print: String::new(),
                }));
            }
        }
    };
    if let Some(turn) = &turn {
        held(session).turns.opened(&file, turn);
    }
    let body = super::papers::read_minded(session, file.clone())?;
    let session = held(session);
    let task = answered(&session, id)?;
    Ok(Some(Opened {
        body: stages::ticked(&task, &body),
        held: writable(&session.state, &file).is_err() || !task.is_open(),
        print: docs::print_of_text(&body),
        file,
    }))
}

#[tauri::command(async)]
pub fn task_doc_make(
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    body: Option<String>,
) -> Answer<Made> {
    making(&session, id, body)
}

pub(crate) fn making(session: &Mutex<Session>, id: String, body: Option<String>) -> Answer<Made> {
    let id = task_id(&id)?;
    let mut session = held(session);
    // Another process may have written since, and a document made twice is two of them.
    session.reload()?;
    if let Some(file) = file_of(&session, id) {
        known(&session, id)?;
        // Someone else made the page while these words were typed over its template.
        if body.is_some() {
            return Err(Refusal::about("documentMoved", file));
        }
        return Ok(Made {
            file,
            print: String::new(),
        });
    }
    let task = open_task(&session, id)?;
    let written = body.is_some();
    let first = body.unwrap_or_else(|| {
        let template = task_docs::template(&task, session.config.locale.as_deref());
        task_docs::opened(&session.state, id, template)
    });
    let (made, created) = task_docs::made_with(
        &session.paths.docs(),
        &session.writer(),
        &session.state,
        task_docs::owner(&session.state, id),
        &first,
        signing(&session.state),
    )
    .map_err(|e| blamed(channel::WINDOW, "a task's document could not be made", e))?;
    let Op::DocAdd { d, .. } = &made else {
        return Err(Refusal::of("internal"));
    };
    let file = d.file.clone();
    session.commit_all(vec![made])?;
    // Words that reached the disk first are newer than what was typed over the page they replace.
    if written && !created {
        return Err(Refusal::about("documentMoved", file));
    }
    // Minded as made, so whatever an agent writes into it next is woven, not written over.
    if created {
        session.mind_body(&file, &docs::settled(&first));
    }
    let print = match created {
        true => docs::print_of_text(&first),
        false => String::new(),
    };
    Ok(Made { file, print })
}

// Each call may write events, so it answers a block left or a box ticked, never a keystroke.
#[tauri::command(async)]
pub fn task_doc_settled(
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    before: Option<String>,
    now: String,
    renamed: Option<Vec<(String, String)>>,
) -> Answer<Option<Task>> {
    caught("task_doc_settled", || {
        settling(&session, id, before, now, renamed)
    })?
}

fn settling(
    session: &Mutex<Session>,
    id: String,
    before: Option<String>,
    now: String,
    renamed: Option<Vec<(String, String)>>,
) -> Answer<Option<Task>> {
    let id = task_id(&id)?;
    let mut session = held(session);
    // Steps an assistant added from another process count before the text is weighed against them.
    session.reload()?;
    let task = answered(&session, id)?;
    // A block left by the very click that closed the task has nothing left to settle into.
    if !task.is_open() {
        return Ok(None);
    }
    let file = file_of(&session, id).ok_or_else(|| Refusal::of("noSuchDoc"))?;
    writable(&session.state, &file)?;
    if session.moved(&file) {
        return Err(Refusal::about("documentMoved", file));
    }
    let renamed = renamed.unwrap_or_default();
    let mut ops = stages::reconciled_with(&task, before.as_deref(), &now, &renamed);
    let at = jiff::Timestamp::now().as_second();
    if let Some(before) = &before {
        let paged = paged::paged(task.id, before, &now);
        ops.extend(paged::quieted(paged, &session.written, at));
    }
    if ops.is_empty() {
        return Ok(None);
    }
    let sent = ops.clone();
    session.commit_all(ops)?;
    paged::told(&mut session.written, &sent, at);
    answered(&session, id).map(Some)
}

// Words typed over a page that moved on meanwhile are woven into it, so neither side is lost.
#[tauri::command(async)]
pub fn task_doc_merge(
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    base: String,
    mine: String,
    prefer: Option<String>,
    turn: Option<super::turns::Turn>,
    unheard: Option<Vec<u64>>,
) -> Answer<bool> {
    let mine_stands = prefer.as_deref() == Some("mine");
    let by = By {
        turn,
        unheard: unheard.unwrap_or_default(),
    };
    caught("task_doc_merge", || {
        merging(&session, id, base, mine, mine_stands, by)
    })?
}

/// The turn a weave comes in, and those its window sent before and was never answered.
#[derive(Default)]
struct By {
    turn: Option<super::turns::Turn>,
    unheard: Vec<u64>,
}

impl By {
    // One that landed unheard is what these words were typed over: the window weaves them again from it.
    fn presented(&self, session: &mut Session, file: &str) -> Answer<()> {
        let Some(turn) = &self.turn else {
            return Ok(());
        };
        session.turns.weaves(file, turn)?;
        match session.turns.last_landed(file, turn) {
            Some(n) if self.unheard.contains(&n) => {
                Err(Refusal::about("documentMoved", file).with_landed(Some(n)))
            }
            _ => Ok(()),
        }
    }

    fn landed(&self, session: &mut Session, file: &str) {
        if let Some(turn) = &self.turn {
            session.turns.landed(file, turn);
        }
    }
}

fn merging(
    session: &Mutex<Session>,
    id: String,
    base: String,
    mine: String,
    mine_stands: bool,
    by: By,
) -> Answer<bool> {
    let id = task_id(&id)?;
    held(session).reload()?;
    let (mut session, alone) = super::papers::held_alone(session)?;
    let task = open_task(&session, id)?;
    let file = file_of(&session, id).ok_or_else(|| Refusal::of("noSuchDoc"))?;
    by.presented(&mut session, &file)?;
    writable(&session.state, &file)?;
    let root = session.paths.docs();
    for _ in 0..WEAVES_AT_MOST {
        let raw =
            docs::read(&root, &file).map_err(|e| failed(e, "a task's page could not be read"))?;
        // The page was shown with the task's ticks on, which the disk may lack: alike but for them, nobody wrote.
        let theirs = stages::ticked(&task, &raw);
        let woven = match docs::unchanged(&stages::ticked(&task, &base), &theirs) {
            true => Some(mine.clone()),
            false => {
                merge::merged(&base, &mine, &raw).or_else(|| merge::merged(&base, &mine, &theirs))
            }
        };
        let merged = match woven {
            Some(merged) => merged,
            None if mine_stands => super::weaving::ended_as(
                &raw,
                merge::merged_preferring(&base, &mine, &raw)
                    .map_or_else(|| mine.clone(), |one| one.whole),
            ),
            None => {
                witness::note(
                    channel::STORE,
                    "a task's page changed on both sides and could not be merged",
                    &[("task", Fact::Id(id.to_string()))],
                );
                return Ok(false);
            }
        };
        let (whole, renamed) = stages::ticked_as_left(&task, &base, &mine, &merged);
        let changed = !docs::unchanged(&raw, &whole);
        if changed {
            let seen = docs::print_of_text(&raw);
            let writer = session.writer();
            let landed = match mine_stands {
                true => docs::rewrite(&alone, &writer, &file, &whole, &seen)
                    .map(|made| made != docs::Rewrite::Moved),
                false => docs::write_over(&alone, &writer, &file, &whole, &seen),
            }
            .map_err(|e| failed(e, "a task's page could not be written"))?;
            if !landed {
                continue;
            }
        }
        drop(alone);
        by.landed(&mut session, &file);
        if changed {
            session.corpus.forget(&file);
            let hand = signing(&session.state);
            session.retell(&file, &whole, hand);
        }
        session.mind_body(&file, &docs::settled(&whole));
        // Refused from here on, the page is written all the same: only its steps are still to be told.
        reconciled_into(&mut session, &task, &theirs, &whole, &renamed)
            .map_err(|refused| refused.with_landed(by.turn.as_ref().map(|turn| turn.n)))?;
        return Ok(true);
    }
    Err(Refusal::about("documentMoved", file))
}

const WEAVES_AT_MOST: usize = 3;

fn failed(e: tisty_core::Error, what: &'static str) -> Refusal {
    match e.held_open() {
        true => Refusal::of("documentHeldOpen"),
        false => blamed(channel::WINDOW, what, e),
    }
}

/// A page rewritten whole hands the task its boxes and sections, weighed against what the page said ticked as the task had it.
pub(crate) fn reconciled_into(
    session: &mut Session,
    task: &Task,
    theirs: &str,
    whole: &str,
    renamed: &[(String, String)],
) -> Answer<()> {
    let mut ops = stages::reconciled_with(task, Some(theirs), whole, renamed);
    let at = jiff::Timestamp::now().as_second();
    let paged = paged::paged(task.id, theirs, whole);
    ops.extend(paged::quieted(paged, &session.written, at));
    if !ops.is_empty() {
        let sent = ops.clone();
        session.commit_all(ops)?;
        paged::told(&mut session.written, &sent, at);
    }
    Ok(())
}

// A task's page coming back hands the task its properties and words; anything else is a document.
#[tauri::command(async)]
pub fn task_page_import(
    session: tauri::State<'_, Mutex<Session>>,
    from: String,
    anyway: Option<bool>,
) -> Answer<Option<String>> {
    let anyway = anyway.unwrap_or(false);
    let from = std::path::Path::new(&from);
    let markdown = from
        .extension()
        .is_some_and(|one| one.eq_ignore_ascii_case("md") || one.eq_ignore_ascii_case("markdown"));
    if !markdown {
        return Ok(None);
    }
    let own = super::carrying::tistys_own(&held(&session));
    super::carrying::outside_tisty(&own, from)?;
    let (raw, _) = super::carrying::read_any(from)?;
    let zone = jiff::tz::TimeZone::system();
    let tz = zone.iana_name().unwrap_or("UTC").to_string();
    let mut session = held(&session);
    session.reload()?;
    let Some(id) = task_front::read(&raw, &tz).task else {
        return Ok(None);
    };
    if !session.state.tasks.contains_key(&id) {
        return Ok(None);
    }
    // Refused before the files beside it are brought in, so a refusal leaves none behind.
    open_task(&session, id)?;
    if let Some(file) = file_of(&session, id) {
        writable(&session.state, &file)?;
        behind(&session, &raw, &file, &tz, anyway)?;
    }
    let own: Vec<std::path::PathBuf> = [
        session.paths.data(),
        session.paths.config(),
        session.paths.cache(),
    ]
    .iter()
    .filter_map(|one| one.canonicalize().ok())
    .collect();
    let mut reach = |at: &std::path::Path| {
        let at = at
            .canonicalize()
            .map_err(|_| "no file is there".to_string())?;
        match own.iter().any(|one| at.starts_with(one)) {
            true => Err("it is one of Tisty's own files".to_string()),
            false => Ok(at),
        }
    };
    let (body, brought) = beside::brought(
        &session.paths,
        from,
        &raw,
        &mut beside::Way {
            reach: &mut reach,
            outside: "",
            notes: false,
            came: attach::Via::Imported,
        },
    );
    let file = task_front::read(&body, &tz)
        .task
        .and_then(|id| file_of(&session, id).map(|file| (id, file)));
    let was = file
        .as_ref()
        .and_then(|(_, file)| docs::read(&session.paths.docs(), file).ok());
    let Some(taken) = task_front::taken_in(&session.state, &body, was.as_deref(), &tz) else {
        return Ok(None);
    };
    let id = taken.task;
    let mut ops = brought.told;
    ops.extend(taken.ops);
    let mut over = file.map(|(_, file)| file);
    if let Some(file) = &over {
        writable(&session.state, file)?;
    } else {
        let (made, created) = task_docs::made_with(
            &session.paths.docs(),
            &session.writer(),
            &session.state,
            task_docs::owner(&session.state, id),
            &taken.body,
            signing(&session.state),
        )
        .map_err(|e| blamed(channel::WINDOW, "a task's document could not be made", e))?;
        if let (false, Op::DocAdd { d, .. }) = (created, &made) {
            over = Some(d.file.clone());
        }
        ops.push(made);
    }
    if !ops.is_empty() {
        session.commit_all(ops)?;
    }
    if let Some(file) = over {
        let root = session.paths.docs();
        docs::write_by(&root, &session.writer(), &file, &taken.body)
            .map_err(|e| blamed(channel::WINDOW, "a task's page could not be written", e))?;
        session.mind_body(&file, &docs::settled(&taken.body));
        session.corpus.forget(&file);
        let hand = signing(&session.state);
        session.retell(&file, &taken.body, hand);
    }
    Ok(Some(id.to_string()))
}

// An old copy would take away what the task and its page hold now, so the person says so first.
fn behind(session: &Session, raw: &str, file: &str, tz: &str, anyway: bool) -> Answer<()> {
    let was = docs::read(&session.paths.docs(), file).ok();
    let takes = task_front::taken_in(&session.state, raw, was.as_deref(), tz)
        .is_some_and(|taken| taken.takes_away);
    match (takes, anyway) {
        (true, false) => Err(Refusal::of("taskPageBehind")),
        (true, true) => {
            witness::warn(
                channel::STORE,
                "an old copy of a task's page was brought in anyway",
                &[("at", Fact::Id(file.to_string()))],
            );
            Ok(())
        }
        (false, _) => Ok(()),
    }
}

pub(crate) fn settled_after(session: &mut Session, id: TaskId) {
    if let Some(file) = file_of(session, id) {
        session.corpus.forget(&file);
    }
    let _ = session.reload();
}

#[cfg(test)]
#[path = "task_docs_merge_test.rs"]
mod merge_mine_tests;

#[cfg(test)]
#[path = "task_docs_make_test.rs"]
mod make_tests;

#[cfg(test)]
#[path = "task_docs_open_test.rs"]
mod open_tests;
