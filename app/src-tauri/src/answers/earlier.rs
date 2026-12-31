use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Mutex;

use tisty_core::api::documents::history::{self, named};
use tisty_core::api::mcp::agent::through_plugin;
use tisty_core::model::DocId;
use tisty_core::witness::channel;
use tisty_core::{Event, Op, Task};

use super::papers::{book_of, named_anew, one_step_back, writable};
use crate::{Answer, Refusal, Session, blamed, caught, held, signing};
use tisty_core::api::documents::attach;
use tisty_core::api::documents::docs;
use tisty_core::api::tasks::stages;
use tisty_core::api::tasks::task_docs;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Earlier {
    print: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    wrote: Option<String>,
    replaced: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    via: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    kept_by: Option<String>,
    bytes: u64,
    here: bool,
    /// Under which names it was kept, and by whom.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    names: Vec<NamedBy>,
}

#[derive(serde::Serialize)]
struct NamedBy {
    name: String,
    via: String,
}

/// `kept` counts every body on the shelf, the step back and one that says what the document says now included.
#[derive(serde::Serialize)]
pub struct Shelf {
    versions: Vec<Earlier>,
    kept: usize,
}

pub struct Asked {
    doc: Option<DocId>,
    data: PathBuf,
    machines: history::Machines,
    days: u32,
}

pub fn asked(session: &Session, id: &str) -> Asked {
    let machines = history::Machines::of(
        &session.state,
        &session.config.device_id,
        session.config.agent_id.as_ref(),
    );
    Asked {
        doc: session
            .state
            .docs
            .values()
            .find(|one| one.file == id)
            .map(|one| one.id),
        data: session.paths.data().to_path_buf(),
        machines,
        days: session.config.history_days(),
    }
}

pub fn listed(
    asked: &Asked,
    log: &[Event],
    id: &str,
    now: jiff::Timestamp,
) -> Answer<Vec<history::Row>> {
    let Some(doc) = asked.doc else {
        return Err(Refusal::about("noSuchDoc", id.to_string()));
    };
    let machines = asked.machines.clone().told_by(log);
    Ok(history::rows(
        &asked.data,
        id,
        &history::logged(log, doc),
        asked.days,
        now,
        |device| machines.elsewhere(device),
    ))
}

#[tauri::command(async)]
pub fn doc_versions(session: tauri::State<'_, Mutex<Session>>, id: String) -> Answer<Shelf> {
    shelf(&session, &id)
}

pub fn shelf(session: &Mutex<Session>, id: &str) -> Answer<Shelf> {
    let (log, asked) = super::tasks::unheld_log(session, |session| asked(session, id))?;
    let rows = listed(&asked, &log, id, jiff::Timestamp::now())?;
    let kept = history::versions(&asked.data, id);
    let mut versions: Vec<Earlier> = rows
        .into_iter()
        .map(|one| Earlier {
            print: one.print,
            wrote: one.wrote.map(|at| at.to_string()),
            replaced: one.replaced.to_string(),
            via: one.via,
            by: one.device.map(|device| device.0),
            kept_by: one.kept_by.map(|device| device.0),
            bytes: one.bytes,
            here: one.here,
            names: Vec::new(),
        })
        .collect();
    // Read once: a long history is walked for each name.
    let mut times: Vec<jiff::Timestamp> = versions.iter().map(Earlier::at).collect();
    let on_the_shelf: HashSet<&str> = kept.iter().map(|had| had.print.as_str()).collect();
    let mut apart = 0;
    for (one, names) in with_a_name(&asked.data, id) {
        apart += usize::from(!on_the_shelf.contains(one.print.as_str()));
        match versions.iter_mut().find(|had| had.print == one.print) {
            Some(had) => (had.names, had.here) = (names, true),
            None => {
                let at = one.at.to_string();
                let older = times.iter().position(|had| *had < one.at);
                let place = older.unwrap_or(versions.len());
                let version = Earlier {
                    print: one.print,
                    wrote: None,
                    replaced: at,
                    via: None,
                    by: None,
                    kept_by: None,
                    bytes: one.bytes,
                    here: true,
                    names,
                };
                versions.insert(place, version);
                times.insert(place, one.at);
            }
        }
    }
    Ok(Shelf {
        kept: kept.len() + apart,
        versions,
    })
}

impl Earlier {
    fn at(&self) -> jiff::Timestamp {
        self.replaced.parse().unwrap_or_default()
    }
}

/// Those somebody kept under a name, which stay though the plugin that did is gone. One list that cannot be read hides only
/// its names.
fn with_a_name(data: &std::path::Path, id: &str) -> Vec<(named::Listed, Vec<NamedBy>)> {
    let all = named::all(data, id).unwrap_or_default().into_iter();
    let names = |one: &named::Listed| -> Vec<NamedBy> {
        let named = |keep: &named::Keep| {
            Some(NamedBy {
                name: keep.name.clone()?,
                via: through_plugin(&keep.by),
            })
        };
        one.keeps.iter().filter_map(named).collect()
    };
    all.map(|one| (names(&one), one))
        .filter(|(names, _)| !names.is_empty())
        .map(|(names, one)| (one, names))
        .collect()
}

pub fn read(session: &Session, id: &str, print: &str) -> Answer<String> {
    named::read(session.paths.data(), id, print)
        .and_then(|body| String::from_utf8(body).ok())
        .ok_or_else(|| Refusal::of("versionGone"))
}

#[tauri::command(async)]
pub fn doc_version(
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    print: String,
) -> Answer<String> {
    read(&held(&session), &id, &print)
}

fn page_of_task(session: &Session, id: &str) -> Answer<Option<Task>> {
    let Some(task) = task_docs::behind(&session.state).get(id).copied() else {
        return Ok(None);
    };
    match session.state.tasks.get(&task) {
        Some(one) if one.is_open() => Ok(Some(one.clone())),
        _ => Err(Refusal::of("taskClosed")),
    }
}

/// What a document says now, and what it would say with an earlier version put back.
pub struct Returning {
    pub now: String,
    pub will: String,
    task: Option<Task>,
}

/// A task's page comes back with its words alone: its boxes stay as the task has them, since the file's may be stale.
pub fn returning(session: &mut Session, id: &str, was: &str) -> Answer<Returning> {
    // Only the task's own words hold its boxes: a step's page comes back like any document.
    let task = match task_docs::owned(id) {
        Some(_) => {
            session.reload()?;
            page_of_task(session, id)?
        }
        None => None,
    };
    writable(&session.state, id)?;
    super::agents_homes::read_here(session, id)?;
    let now = docs::read(&session.paths.docs(), id)
        .map_err(|e| blamed(channel::WINDOW, "a document could not be read", e))?;
    let will = match &task {
        Some(task) => stages::ticked(task, was),
        None => task_docs::with_task_kept(&now, was),
    };
    match docs::unchanged(&now, &will) {
        true => Err(Refusal::of("versionSame")),
        false => Ok(Returning { now, will, task }),
    }
}

pub fn put_back(session: &mut Session, id: &str, was: &str) -> Answer<docs::Doc> {
    let coming = returning(session, id, was)?;
    returned(session, id, coming, |writer| writer)
}

/// `kept` says how the history takes what the document said until now.
pub fn returned(
    session: &mut Session,
    id: &str,
    coming: Returning,
    kept: impl for<'a> FnOnce(history::Writer<'a>) -> history::Writer<'a>,
) -> Answer<docs::Doc> {
    returned_as(session, id, coming, true, kept)
}

/// `approved` says whether the person ever said yes to what comes back: a plugin may have written it.
pub fn returned_as(
    session: &mut Session,
    id: &str,
    Returning {
        now,
        will: was,
        task,
    }: Returning,
    approved: bool,
    kept: impl for<'a> FnOnce(history::Writer<'a>) -> history::Writer<'a>,
) -> Answer<docs::Doc> {
    let root = session.paths.docs();
    let print = attach::printed(now.as_bytes());
    let undone = session
        .state
        .docs
        .values()
        .find(|one| one.file == id)
        .filter(|one| {
            one.compacted
                .as_ref()
                .is_some_and(|done| done.undone_by(&now, &was))
        })
        .map(|one| one.id);
    let made =
        docs::rewrite(&root, &kept(session.writer()), id, &was, &print).map_err(|e| match e {
            tisty_core::Error::AlreadyRunning => Refusal::of("documentBeingWritten"),
            _ => blamed(channel::WINDOW, "a document could not be written", e),
        })?;
    let whole = match made {
        docs::Rewrite::Moved => return Err(Refusal::about("documentMoved", id)),
        docs::Rewrite::Made { whole, .. } => whole,
    };
    session.mind_body(id, &docs::settled(&whole));
    session.corpus.forget(id);
    let title = docs::titled(&whole);
    let book = book_of(session, id, &title);
    let hand = signing(&session.state);
    match approved {
        true => session.retell_written(id, &whole, hand),
        false => session.retell(id, &whole, hand),
    };
    let docs = session.paths.docs();
    named_anew(session, &docs, book, id, &title);
    if let Some(task) = &task {
        let theirs = stages::ticked(task, &now);
        super::task_docs::reconciled_into(session, task, &theirs, &whole, &[])?;
    }
    // The body is back already; a mark left standing is a lesser wrong than reporting the undo as failed.
    if let Some(doc) = undone
        && let Err(e) = session.commit(Op::DocUncompacted { id: doc })
    {
        tisty_core::witness::warn(
            tisty_core::witness::channel::STORE,
            "a document went back past its compaction but the mark stayed",
            &[("why", tisty_core::witness::Fact::Why(e.to_string()))],
        );
    }
    Ok(docs::Doc {
        title,
        id: id.to_string(),
    })
}

pub fn went_back(session: &mut Session, id: &str) -> Answer<docs::Doc> {
    writable(&session.state, id)?;
    super::agents_homes::read_here(session, id)?;
    let Some(was) = one_step_back(session, id) else {
        return Err(Refusal::of("nothingKeptBeside"));
    };
    put_back(session, id, &was)
}

#[tauri::command(async)]
pub fn doc_back(
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    turn: Option<super::turns::Turn>,
) -> Answer<docs::Doc> {
    caught("doc_back", || {
        super::turns::in_turn(
            &mut held(&session),
            &id,
            turn,
            |session| went_back(session, &id),
            |_| true,
        )
    })?
}

pub fn went_back_to(session: &mut Session, id: &str, print: &str) -> Answer<docs::Doc> {
    let was = read(session, id, print)?;
    put_back(session, id, &was)
}

#[tauri::command(async)]
pub fn doc_back_to(
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    print: String,
    turn: Option<super::turns::Turn>,
) -> Answer<docs::Doc> {
    caught("doc_back_to", || {
        super::turns::in_turn(
            &mut held(&session),
            &id,
            turn,
            |session| went_back_to(session, &id, &print),
            |_| true,
        )
    })?
}

pub fn emptied(session: &Session, door: &(impl docs::Door + ?Sized), id: &str) -> Answer<usize> {
    history::empty(door, session.paths.data(), id).map_err(|e| match e {
        tisty_core::Error::AlreadyRunning => Refusal::of("documentBeingWritten"),
        _ => blamed(
            channel::WINDOW,
            "a document's history could not be emptied",
            e,
        ),
    })
}

#[tauri::command(async)]
pub fn doc_history_empty(session: tauri::State<'_, Mutex<Session>>, id: String) -> Answer<usize> {
    let (session, alone) = super::papers::held_alone(&session)?;
    emptied(&session, &alone, &id)
}

/// One with a name goes only when the person says so.
#[tauri::command(async)]
pub fn doc_version_let_go(
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    print: String,
) -> Answer<()> {
    let paths = held(&session).paths.clone();
    named::unnamed(&paths.docs(), paths.data(), &id, &print).map_err(|e| match e {
        tisty_core::Error::AlreadyRunning => Refusal::of("documentBeingWritten"),
        _ => blamed(
            channel::WINDOW,
            "a version kept under a name could not be taken out",
            e,
        ),
    })
}

pub fn kept_days(session: &mut Session, days: u32) -> Answer<u32> {
    if !history::DAYS.contains(&days) {
        return Err(Refusal::of("notAHistoryLimit"));
    }
    session.keep(|config| config.history_days = Some(days))?;
    Ok(session.config.history_days())
}

#[tauri::command]
pub fn keep_history_days(session: tauri::State<'_, Mutex<Session>>, days: u32) -> Answer<u32> {
    kept_days(&mut held(&session), days)
}

#[cfg(test)]
#[path = "earlier_test.rs"]
mod tests;
