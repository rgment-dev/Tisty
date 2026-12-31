use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::Value;
use tisty_core::Paths;
use tisty_core::State;
use tisty_plugin::bridge::{Method, holds};
use tisty_plugin::calls::computer::{PlatformListWsl, SyncCheck};
use tisty_plugin::calls::docs::DocsListFolders;
pub use tisty_plugin::calls::docs::{Body, DocCard, LONGEST_BODY};
use tisty_plugin::calls::json;
use tisty_plugin::calls::linked::{LinkedAsk, LinkedCheck, LinkedGet, LinkedListArgs};
use tisty_plugin::calls::own::SettingsGet;
use tisty_plugin::calls::tasks::{TaskCard, TaskRead, TasksListLists};
pub use tisty_plugin::calls::{Fault, Listed, Refused};
use tisty_plugin::record::Installed;

use crate::plugin_docs::HandAt;
use crate::plugin_journal::hand_named;
use crate::plugin_letting;
use crate::plugins::Pass;
use crate::plugins::door::pass;
use crate::plugins::door::sight::Sight;
use crate::plugins::door::standing;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::os_folders::Doors;
use crate::plugins::kept::why;
use crate::plugins::running::capture::Captures;
use crate::{Session, held};

#[path = "plugin_bridge_agents.rs"]
pub mod agents;
#[path = "plugin_bridge_aimed.rs"]
pub mod aimed;
#[path = "plugin_bridge_asked.rs"]
mod asked;
#[path = "plugin_bridge_blocks.rs"]
mod blocks;
#[path = "plugin_bridge_calls.rs"]
mod calls;
#[path = "plugin_bridge_cards.rs"]
pub mod cards;
#[path = "plugin_bridge_draw.rs"]
mod draw;
#[path = "plugin_bridge_entries.rs"]
mod entries;
#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugin_bridge_fields.rs"]
pub mod fields;
#[path = "plugin_bridge_files.rs"]
pub mod files;
#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugin_bridge_folders.rs"]
pub mod folders;
#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugin_bridge_hidden.rs"]
pub mod hidden;
#[path = "plugin_bridge_led.rs"]
mod led;
#[path = "plugin_bridge_linked.rs"]
pub(crate) mod linked;
#[path = "plugin_bridge_links.rs"]
mod links;
#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugin_bridge_listing.rs"]
mod listing;
// What a plugin sends off this computer, kept here so only the bridge can call it.
#[path = "plugin_bridge_marks.rs"]
mod marks;
#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugin_bridge_network.rs"]
mod network;
#[path = "plugin_bridge_notices.rs"]
mod notices;
#[path = "plugin_bridge_process.rs"]
pub mod process;
#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugin_bridge_promised.rs"]
pub mod promised;
#[path = "plugin_bridge_proposed.rs"]
pub mod proposed;
#[path = "plugin_bridge_search.rs"]
mod search;
#[path = "plugin_bridge_words.rs"]
pub(crate) mod words;

use words::Words;
pub use words::{class_kept, own_kinds};

pub(crate) use crate::plugins::door::lacks;
pub use crate::plugins::door::standing::{folders_kept, folders_of, knocked};
pub use crate::plugins::kept::os_folders::FolderKept;
pub(crate) use agents::undone;
pub use asked::{Approval, linked_approved, only_own};
pub use calls::{Calls, Ticket};
#[cfg(test)]
pub use calls::{MOST_EARLY, MOST_RUNNING};
#[cfg(any(test, tisty_flag = "plugin_api_next"))]
pub use calls::{patience, until_free};
use lacks::Lacks;
pub(crate) use led::linked_to;
#[allow(unused_imports, reason = "Windows brings a press back by an address")]
pub use notices::pressed as notice_pressed;
pub use notices::{Pressed as NoticePressed, gone as notices_gone, told as notices_told};

#[derive(Debug)]
pub enum Planned {
    Ready(Value),
    Task(TaskRead, Option<String>),
    Search(Box<search::Asked>),
    Blocks(Box<blocks::Asked>),
    Doc(entries::Whole),
    Entries(entries::Asked),
    Draw(draw::Asked),
    Network(links::Drawn),
    Card(Sight, String),
    Own(String, crate::plugins::kept::own::Asked),
    Settings(Box<Installed>, crate::plugins::kept::settings::Named),
    Distros,
    Sessions(crate::plugin_sessions::Asked),
    LinkedList(Vec<String>),
    LinkedGet(Vec<String>, String),
    LinkedCheck(String, Vec<String>, Option<String>),
    LinkedAsk(Box<Installed>, Option<Vec<String>>),
    LinkedPropose(proposed::Asked),
    Process(process::Asked),
    LinkedTogether(Vec<proposed::Asked>),
}

#[cfg(test)]
pub fn plan(
    state: &State,
    record: &Installed,
    method: Method,
    args: &Value,
) -> Result<Planned, Refused> {
    admitted(record, method)?;
    plan_until(state, Path::new(""), record, method, args, &|| false).map_err(|fault| fault.why)
}

// The one place a call's permission is asked, before any of it is done, so no method answers for its own.
pub(crate) fn admitted(record: &Installed, method: Method) -> Result<(), Refused> {
    lacks::person(record, method).map_or(Ok(()), |lacks| Err(Refused::Lacks(lacks)))
}

// Decided on a snapshot of the state, never under the session lock; a stopped call gives up between items.
pub fn plan_until(
    state: &State,
    docs: &Path,
    record: &Installed,
    method: Method,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Planned, Fault> {
    let planned = planned(state, docs, record, method, args, stopped)?;
    if stopped() {
        return Err(Refused::Cancelled.into());
    }
    Ok(planned)
}

fn proposing(mut all: Vec<proposed::Asked>) -> Planned {
    match all.len() {
        1 => Planned::LinkedPropose(all.remove(0)),
        _ => Planned::LinkedTogether(all),
    }
}

fn planned(
    state: &State,
    docs: &Path,
    record: &Installed,
    method: Method,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Planned, Fault> {
    match method {
        Method::TasksList => {
            let cards = cards::tasks_listed(state, record, args, stopped)?;
            Ok(Planned::Ready(json(&cards)?))
        }
        Method::TasksGet => {
            let (read, page) = cards::task_asked(state, record, args)?;
            Ok(Planned::Task(read, page))
        }
        Method::TasksListRecords | Method::TasksListNotes => {
            let said = crate::plugin_journal::answered(state, record, method, args)?;
            Ok(Planned::Ready(said))
        }
        Method::AgentsListSessions => {
            let asked = crate::plugin_sessions::asked(state, record, args)?;
            Ok(Planned::Sessions(asked))
        }
        Method::DocsList => {
            let cards = cards::docs_listed(state, record, args, stopped)?;
            Ok(Planned::Ready(json(&cards)?))
        }
        Method::DocsGet => Ok(Planned::Doc(entries::whole_asked(state, record, args)?)),
        Method::DocsListEntries => Ok(Planned::Entries(entries::asked(state, record, args)?)),
        Method::DocsDraw => Ok(Planned::Draw(draw::asked(state, record, args)?)),
        Method::TasksSearch | Method::DocsSearch => {
            let asked = search::asked(state, record, method, args, stopped)?;
            Ok(Planned::Search(Box::new(asked)))
        }
        Method::DocsListBlocks => {
            let asked = blocks::asked(state, record, args, stopped)?;
            Ok(Planned::Blocks(Box::new(asked)))
        }
        Method::LinksGetNetwork => {
            let asked = links::network_asked(state, docs, record, args)?;
            Ok(Planned::Network(asked))
        }
        Method::TasksListLists => {
            let TasksListLists {} = tisty_plugin::calls::read(args)?;
            Ok(Planned::Ready(json(&cards::lists(state, record))?))
        }
        Method::DocsListFolders => {
            let DocsListFolders {} = tisty_plugin::calls::read(args)?;
            Ok(Planned::Ready(json(&cards::folders(state, record))?))
        }
        Method::LinksGetCard => {
            let (sight, id) = links::card_asked(state, docs, record, args)?;
            Ok(Planned::Card(sight, id))
        }
        Method::LinkedList => {
            let LinkedListArgs {} = tisty_plugin::calls::read(args)?;
            Ok(Planned::LinkedList(record.linked.clone()))
        }
        Method::LinkedGet => {
            let LinkedGet { path } = tisty_plugin::calls::read(args)?;
            Ok(Planned::LinkedGet(record.linked.clone(), path))
        }
        Method::LinkedCheck => {
            let LinkedCheck { path } = tisty_plugin::calls::read(args)?;
            Ok(Planned::LinkedCheck(
                record.id.clone(),
                record.linked.clone(),
                path.0,
            ))
        }
        Method::LinkedPropose => Ok(proposing(proposed::changes(args, proposed::asked)?)),
        Method::LinkedResolve => Ok(proposing(proposed::changes(args, proposed::resolving)?)),
        Method::ProcessesRun => Ok(Planned::Process(process::asked(args)?)),
        Method::LinkedAsk => {
            let LinkedAsk { patterns } = tisty_plugin::calls::read(args)?;
            Ok(Planned::LinkedAsk(
                Box::new(record.clone()),
                patterns.0.map(|all| all.into_iter().collect()),
            ))
        }
        Method::StoreGet | Method::StoreSet | Method::StoreDelete | Method::StoreList => {
            // What only travels opens these calls too, and is never read from here.
            if !holds(record, tisty_plugin::own::PERMISSION) {
                return Err(lacks::of(record, tisty_plugin::own::PERMISSION).into());
            }
            let asked = crate::plugins::kept::own::asked(method, args)?;
            Ok(Planned::Own(record.id.clone(), asked))
        }
        Method::SettingsGet => {
            crate::plugins::door::settings::asked(record)?;
            tisty_plugin::calls::read::<SettingsGet>(args)?;
            Ok(Planned::Settings(
                Box::new(record.clone()),
                crate::plugins::door::settings::named(state, record),
            ))
        }
        Method::PlatformListWsl => {
            tisty_plugin::calls::read::<PlatformListWsl>(args)?;
            Ok(Planned::Distros)
        }
        // Told from the session's settings and places, which a plan on the state does not hold.
        Method::SyncCheck
        | Method::LinksGetFile
        | Method::LinksGetPreview
        | Method::NoticesShow
        | Method::NetworkFetch => Err(Refused::Unknown.into()),
        Method::AgentsCheck
        | Method::AgentsList
        | Method::AgentsGetWaiting
        | Method::AgentsGetReaders
        | Method::AgentsPlanSkill
        | Method::AgentsGetMeters
        | Method::AgentsGet
        | Method::AgentsGetDiff
        | Method::AgentsGetCopy
        | Method::AgentsKeep
        | Method::AgentsGetChanges
        | Method::AgentsResolveChange
        | Method::AgentsSetHere
        | Method::AgentsAddLead
        | Method::AgentsCreateRule
        | Method::AgentsCopyRule
        | Method::AgentsCreateSkill
        | Method::AgentsMoveSkill
        | Method::AgentsResolveShort
        | Method::AgentsListHooks
        | Method::AgentsGetHook
        | Method::AgentsCreateHook
        | Method::AgentsSetHeader
        | Method::AgentsSetHook
        | Method::AgentsRunHook
        | Method::AgentsSetHookEntry
        | Method::AgentsSetMeterMark
        | Method::AgentsListDrafts
        | Method::AgentsResolveDraft
        | Method::AgentsOpenImport
        | Method::AgentsRunSync
        | Method::AgentsSetSync => Err(Refused::Unknown.into()),
        Method::TasksCreate | Method::TasksAddNote => Err(Refused::Unknown.into()),
        Method::DocsUpdate
        | Method::DocsAddEntry
        | Method::DocsAppend
        | Method::DocsCreate
        | Method::DocsUnflag
        | Method::DocsMoveEntry
        | Method::DocsUpdateEntry
        | Method::DocsDeleteEntry
        | Method::UiSetItems
        | Method::TreeShow
        | Method::Next(_) => Err(Refused::Unknown.into()),
    }
}

#[cfg(test)]
pub fn finish(planned: Planned, paths: &Paths) -> Result<Value, Refused> {
    finished(planned, &paths.docs(), Some(paths), None, &|| false).map_err(|fault| fault.why)
}

pub fn finish_until(
    planned: Planned,
    paths: &Paths,
    words: Option<&Words<'_>>,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Fault> {
    if stopped() {
        return Err(Refused::Cancelled.into());
    }
    let value = finished(planned, &paths.docs(), Some(paths), words, stopped)?;
    if stopped() {
        return Err(Refused::Cancelled.into());
    }
    Ok(value)
}

fn finished(
    planned: Planned,
    docs: &Path,
    brain: Option<&Paths>,
    words: Option<&Words<'_>>,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Fault> {
    let said: Result<Value, Refused> = match planned {
        Planned::Ready(value) => Ok(value),
        Planned::Task(read, page) => json(&cards::task_found(read, page, docs, words)),
        Planned::Doc(asked) => json(&entries::whole_found(asked, docs, words)?),
        Planned::Entries(asked) => return entries::found(&asked, docs, words),
        Planned::Draw(asked) => return draw::found(&asked, docs, words, stopped),
        Planned::Search(asked) => search::found(&asked, docs, stopped),
        Planned::Blocks(asked) => {
            let drawer = words.and_then(Words::drawer);
            let paths = brain.ok_or(Refused::Failed)?;
            blocks::found(*asked, paths, drawer.as_deref(), stopped)
        }
        Planned::Network(asked) => links::drawn(asked, brain, stopped),
        Planned::Card(sight, id) => json(&links::card_found((sight, id), brain, stopped)),
        // Its file is read and written only here, after the state's snapshot was let go.
        Planned::Own(id, asked) => {
            let paths = brain.ok_or(Refused::Failed)?;
            crate::plugins::kept::own::answered(&paths.private(), &id, asked)
        }
        Planned::Settings(record, named) => {
            let paths = brain.ok_or(Refused::Failed)?;
            let manifest =
                crate::plugins::kept::approved::approved_manifest(&paths.plugins(), &record)
                    .ok_or(Refused::Failed)?;
            json(&crate::plugins::kept::settings::held_for(
                &paths.private(),
                &record.id,
                &manifest.contributes.settings,
                &named,
            ))
        }
        Planned::Sessions(asked) => {
            let paths = brain.ok_or(Refused::Failed)?;
            json(&crate::plugin_sessions::found(asked, paths))
        }
        Planned::Distros => json(&crate::plugin_bridge_platform::distros()),
        Planned::LinkedList(approved) => {
            let private = brain.ok_or(Refused::Failed)?.private();
            json(&linked::listed_here(&approved, &private, stopped)?)
        }
        Planned::LinkedGet(approved, path) => {
            let private = brain.ok_or(Refused::Failed)?.private();
            json(&linked::read_here(&approved, &path, &private)?)
        }
        // The window alone gets this answer: it shows the places to the person and tells the plugin only the names.
        Planned::LinkedAsk(record, patterns) => {
            let paths = brain.ok_or(Refused::Failed)?;
            json(&asked::targets_here(paths, &record, patterns.as_deref())?)
        }
        // The window alone gets this too: the plugin learns how it ended, never what the file held.
        Planned::LinkedPropose(asked) => {
            json(&proposed::look(words.ok_or(Refused::Failed)?, asked)?)
        }
        Planned::Process(asked) => {
            let record = words.ok_or(Refused::Failed)?.record();
            json(&process::look_here(record, asked, brain)?)
        }
        Planned::LinkedTogether(all) => {
            let words = words.ok_or(Refused::Failed)?;
            let files = proposed::look_together(words, all, stopped)?;
            json(&serde_json::json!({ "kind": "together", "files": files }))
        }
        Planned::LinkedCheck(id, approved, path) => {
            let private = brain.ok_or(Refused::Failed)?.private();
            let whose = (id.as_str(), approved.as_slice());
            let items = led::status_here(&private, whose, path.as_deref(), words, stopped)?;
            json(&Listed::whole(items))
        }
    };
    Ok(said?)
}

#[cfg(test)]
pub fn answer(
    state: &State,
    docs: &Path,
    record: &Installed,
    method: Method,
    args: &Value,
) -> Result<Value, Refused> {
    finished(
        plan(state, record, method, args)?,
        docs,
        None,
        None,
        &|| false,
    )
    .map_err(|fault| fault.why)
}

#[cfg(test)]
pub fn answer_in(
    state: &State,
    paths: &Paths,
    record: &Installed,
    method: Method,
    args: &Value,
) -> Result<Value, Refused> {
    finish(plan(state, record, method, args)?, paths)
}

// The session lock is held only to take the state's snapshot; the snapshot is dropped before any file or index is read.
pub fn call_until(
    session: &Mutex<Session>,
    record: &Installed,
    method: Method,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Fault> {
    admitted(record, method)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    promised::taken(record, method, args)?;
    // The window may since have taken a reading older than what the plugin heard. A store nobody can read now is no refusal.
    if held(session).behind() {
        let _ = caught_up(session);
    }
    #[cfg(tisty_flag = "plugin_api_next")]
    if crate::plugin_next::store::answers(method) {
        return crate::plugin_next::store::call(session, record, method, args, stopped);
    }
    if method == Method::SyncCheck {
        tisty_plugin::calls::read::<SyncCheck>(args)?;
        let said = crate::plugin_bridge_platform::sync_state(&held(session));
        return Ok(json(&said)?);
    }
    if files::answers(method) {
        return files::call(session, record, method, args, stopped);
    }
    if crate::plugin_agents::answers(method) {
        return crate::plugin_agents::call(session, record, method, args, stopped);
    }
    if crate::plugin_tasks::answers(method) {
        return Ok(crate::plugin_tasks::call(session, record, method, args, stopped)?.said);
    }
    #[cfg(tisty_flag = "plugin_api_next")]
    if network::answers(method, args) {
        let (asked, paths) = network::asked(session, record, args, stopped)?;
        return finish_until(Planned::Network(asked), &paths, None, stopped);
    }
    #[cfg(tisty_flag = "plugin_api_next")]
    if let Some(said) = listing::answered(session, record, method, args, stopped) {
        return said;
    }
    // Held until the answer is made, whichever way this ends.
    let _turn = match search::paced(method) {
        true => Some(search::turn(&record.id, method, std::time::Instant::now())?),
        false => None,
    };
    let (state, paths) = {
        let session = held(session);
        (Arc::clone(&session.state), session.paths.clone())
    };
    #[cfg(tisty_flag = "plugin_api_next")]
    if method == Method::DocsListFolders {
        let said = cards::folders_asked(session, (&state, &paths), record, args)?;
        return Ok(promised::to(record, method, json(&said)?));
    }
    let planned = plan_until(&state, &paths.docs(), record, method, args, stopped);
    drop(state);
    let words = Words::of(session, record);
    let said = finish_until(planned?, &paths, Some(&words), stopped)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    let said = promised::to(record, method, said);
    Ok(said)
}

#[tauri::command]
pub async fn plugin_call(
    window: tauri::WebviewWindow,
    id: String,
    call: String,
    method: String,
    args: Value,
    hand: Option<HandAt>,
    page: Option<String>,
) -> Result<Value, Fault> {
    use tauri::Manager;
    let record = window
        .state::<Approved>()
        .record(&id)
        .ok_or(Refused::Stopped)?;
    let method = Method::named(&method).ok_or(Refused::Unknown)?;
    let pass = pass::let_in(record, method)?;
    let until = calls::patience(method);
    let (app, calls) = (window.app_handle(), window.state::<Calls>());
    let (pass, asked) = (Arc::new(pass), Arc::new((args, hand, page)));
    calls::until_free(&calls, (&id, &call), until, |ticket| {
        let (app, label) = (app.clone(), window.label().to_owned());
        let (pass, asked) = (Arc::clone(&pass), Arc::clone(&asked));
        // Off the async runtime: a plugin keeping its calls busy never holds a thread the window needs.
        let work = tauri::async_runtime::spawn_blocking(move || {
            let (args, hand, page) = &*asked;
            crate::UNFINISHED.of_window(&label, || {
                answered(
                    &app,
                    &label,
                    &pass,
                    (method, args, hand.as_ref()),
                    page.as_deref(),
                    &ticket,
                )
            })
        });
        async { work.await.map_err(|_| Refused::Failed)? }
    })
    .await
}

pub(crate) fn answered(
    app: &tauri::AppHandle,
    label: &str,
    pass: &Pass,
    (method, args, hand): (Method, &Value, Option<&HandAt>),
    _page: Option<&str>,
    ticket: &Ticket,
) -> Result<Value, Fault> {
    use tauri::Manager;
    let session = app.state::<Mutex<Session>>();
    let approved = app.state::<Approved>();
    // Taken back while it runs, a permission ends the call it let in.
    let stopped = || ticket.stopped() || !pass.stands(&approved);
    let ended = |fault: Fault| match fault.why {
        Refused::Cancelled if !ticket.stopped() => {
            lacks::taken_back(approved.record(pass.id()).as_ref(), method).into()
        }
        _ => why::told_out(fault),
    };
    #[cfg(tisty_flag = "plugin_api_next")]
    if let Method::Next(door) = method {
        pass.may_go(&session, door.exit).map_err(ended)?;
        let called = crate::plugin_next::Called {
            app,
            label,
            pass,
            door,
            args,
            page: _page,
            hand,
            pressed: hand.is_some(),
            stopped: &stopped,
            asking: &|now| ticket.waits_on_the_person(now),
        };
        return crate::plugin_next::answered(&called).map_err(ended);
    }
    let record = pass.whole();
    let apart = plugin_letting::asked_apart(&session, record, method);
    let apart = apart.map_err(|why| ended(why.into()))?;
    if method == Method::NetworkFetch {
        let said = crate::plugins::calls::network::fetch::call(app, label, pass, args, &stopped)
            .map_err(ended)?;
        #[cfg(tisty_flag = "plugin_api_next")]
        let said = promised::to(record, method, said);
        return Ok(said);
    }
    if notices::answers(method) {
        return notices::call(app, record, args, &stopped).map_err(ended);
    }
    if method == Method::UiSetItems {
        return crate::plugin_items::call(app, label, record, args, &stopped).map_err(ended);
    }
    if method == Method::TreeShow {
        return crate::plugin_trees::call(app, record, args, &stopped).map_err(ended);
    }
    let writes = crate::plugin_docs::answers(method)
        || crate::plugin_tasks::answers(method)
        || matches!(method, Method::StoreSet | Method::StoreDelete);
    // It reads and writes with the session free too, so it is counted from end to end.
    let _asked = writes.then(|| crate::UNFINISHED.after());
    if crate::plugin_docs::answers(method) {
        let hand = crate::plugin_docs::handed(app, record, hand);
        if method == Method::DocsDeleteEntry {
            let shown = crate::plugin_docs::leaving(&session, record, args, &hand, &stopped);
            return Ok(json(&shown.map_err(ended)?)?);
        }
        let written = crate::plugin_docs::call(&session, record, method, args, &hand, &stopped);
        #[cfg(tisty_flag = "plugin_api_next")]
        if crate::plugin_next::filing::tries_new(method, args) {
            let place = (app, label, record);
            return crate::plugin_next::filing::tried_new(place, args, written).map_err(ended);
        }
        let written = written.map_err(ended)?;
        app.state::<Captures>().written(&record.id, args);
        return Ok(crate::plugin_docs::said(app, record, written));
    }
    if crate::plugin_tasks::answers(method) {
        let written =
            crate::plugin_tasks::call(&session, record, method, args, &stopped).map_err(ended)?;
        return Ok(crate::plugin_tasks::said(app, record, written));
    }
    let said = call_until(&session, record, method, args, &stopped).map_err(ended)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    if writes {
        crate::plugin_next::live::moved(app, tisty_plugin::watching::STORE, Some(&record.id));
        crate::plugin_mirroring::owned(app, record);
    }
    Ok(plugin_letting::marked(said, apart))
}

#[tauri::command]
pub async fn plugin_standing(
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    calls: tauri::State<'_, Calls>,
    id: String,
    method: String,
    path: Option<String>,
) -> Result<Option<Lacks>, Fault> {
    use tauri::Manager;
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    let method = Method::named(&method).ok_or(Refused::Unknown)?;
    let ticket = calls.begin(&id, &ulid::Ulid::generate().to_string())?;
    let said = tauri::async_runtime::spawn_blocking(move || {
        let _place = ticket;
        let (private, shared) = folders_of(&held(&app.state::<Mutex<Session>>()));
        let doors = Doors::here(&private);
        let said = linked::with_bases_here(|bases| {
            standing::standing(&record, method, path.as_deref(), &doors, bases)
        })?;
        Ok::<_, Refused>(said.or_else(|| match method {
            Method::LinksGetPreview => files::shared_shut(&private, shared.as_deref()),
            _ if notices::answers(method) => notices::lacking_now(&app),
            _ => plugin_letting::lacking(&private, &record, method),
        }))
    });
    Ok(said.await.map_err(|_| Refused::Failed)??)
}

#[tauri::command]
pub async fn plugin_knock(
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    id: String,
    path: Option<String>,
) -> Result<(), Fault> {
    use tauri::Manager;
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    let names = linked::with_bases_here(|bases| standing::named(&record, path.as_deref(), bases))?;
    tauri::async_runtime::spawn_blocking(move || {
        let private = held(&app.state::<Mutex<Session>>()).paths.private();
        knocked(&private, &names);
    })
    .await
    .map_err(|_| Refused::Failed.into())
}

#[tauri::command]
pub fn plugin_cancel(calls: tauri::State<'_, Calls>, id: String, call: String) {
    calls.cancel(&id, &call);
}

#[cfg(test)]
#[path = "plugin_bridge_test.rs"]
mod tests;

#[cfg(test)]
#[path = "plugin_bridge_brain_test.rs"]
mod brain_tests;
