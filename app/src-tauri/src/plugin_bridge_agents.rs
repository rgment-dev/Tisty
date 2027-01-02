use std::sync::Mutex;

use tisty_plugin::bridge::Method;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;

use crate::Session;
use crate::plugins::asking::agents::trying::{self, Ended};
use crate::plugins::asking::letting;
use crate::plugins::asking::linked;
use crate::plugins::asking::run_once::{self, Run, held_run};
use crate::plugins::asking::words::Words;
use crate::plugins::asking::writing;
use crate::plugins::door::pass::{self, again};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::calls::Calls;
use crate::plugins::kept::why::undone;

/// The person said yes to the proposal that ticket showed them.
#[tauri::command]
pub async fn plugin_linked_yes(
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    id: String,
    ticket: String,
) -> crate::Answer<()> {
    said_yes(app, &approved, &id, move |session, record| {
        let again = again(record);
        let pass = again(Method::LinkedPropose)?;
        let words = Words::of(session, &pass);
        linked::write(&record.id, &again, &words, &ticket).map(|moved| (moved, ()))
    })
    .await
}

#[tauri::command]
pub async fn plugin_agents_yes(
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    id: String,
    ticket: String,
) -> crate::Answer<()> {
    let window = app.clone();
    said_yes(app, &approved, &id, move |session, record| {
        crate::plugins::asking::agents::resolve::said_yes(
            session,
            (&record.id, &again(record)),
            &ticket,
        )
        .map(|moved| (moved, ()))
    })
    .await?;
    crate::answers::agents_switched::told(&window);
    Ok(())
}

#[tauri::command]
pub async fn plugin_agents_write(
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    id: String,
    ticket: String,
) -> crate::Answer<crate::plugins::asking::agents::write::Written> {
    said_yes(app, &approved, &id, move |session, record| {
        crate::plugins::asking::agents::write::said_yes(
            session,
            (&record.id, &again(record)),
            &ticket,
        )
        .map(|done| (true, done))
    })
    .await
}

/// What the person is shown of a call over documents before it writes: the window alone gets it, and the plugin that
/// made the call was only refused.
#[tauri::command]
pub async fn plugin_docs_shown(
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    id: String,
    method: String,
    args: serde_json::Value,
) -> Result<serde_json::Value, Fault> {
    use tauri::Manager;
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    let method = Method::named(&method).ok_or(Refused::Unknown)?;
    let pass = pass::let_in(record, method)?;
    let looked = tauri::async_runtime::spawn_blocking(move || {
        let _asked = crate::UNFINISHED.after();
        let session = app.state::<Mutex<Session>>();
        crate::plugins::asking::agents::write::shown(&session, &pass, method, &args)
    });
    looked
        .await
        .map_err(|_| Refused::Failed)?
        .map_err(crate::plugins::kept::why::told_out)
}

/// `back`: whether an agent gets again its own entry, which Tisty had taken out, once the hook leaves.
#[tauri::command]
pub async fn plugin_agents_hook(
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    id: String,
    ticket: String,
    back: bool,
) -> crate::Answer<crate::plugins::asking::agents::write::Written> {
    said_yes(app, &approved, &id, move |session, record| {
        crate::plugins::asking::agents::hooks::said_yes(
            session,
            (&record.id, &again(record)),
            &ticket,
            back,
        )
        .map(|done| (true, done))
    })
    .await
}

#[tauri::command]
pub async fn plugin_agents_entry(
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    id: String,
    ticket: String,
) -> crate::Answer<crate::plugins::asking::agents::write::Written> {
    said_yes(app, &approved, &id, move |session, record| {
        crate::plugins::asking::agents::entry::said_yes(
            session,
            (&record.id, &again(record)),
            &ticket,
        )
        .map(|done| (true, done))
    })
    .await
}

/// The person said yes to trying the hook that ticket showed them: it runs as a script of the plugin does.
#[tauri::command]
pub async fn plugin_agents_try(
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    calls: tauri::State<'_, Calls>,
    id: String,
    ticket: String,
    call: String,
    apart: bool,
) -> Result<Ended, Fault> {
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    let place = calls.begin(&id, &call)?;
    let pass = again(&record)(Method::AgentsRunHook)?;
    held_run(app, pass, place, move |run| {
        let what = || trying::leaving(run.pass.id(), &ticket);
        run.letting.unasked(apart).out_unless_asked(what)?;
        let Run {
            session,
            pass,
            shown,
            stopped,
            ..
        } = run;
        Ok(trying::run(session, pass, &ticket, shown, stopped)?)
    })
    .await
}

/// The person said yes to the script that ticket showed them: it runs now, and the window may stop it.
#[tauri::command]
pub async fn plugin_process_yes(
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    calls: tauri::State<'_, Calls>,
    id: String,
    ticket: String,
    call: String,
    apart: bool,
) -> Result<run_once::Ran, Fault> {
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    let place = calls.begin(&id, &call)?;
    let pass = again(&record)(Method::ProcessesRun)?;
    held_run(app, pass, place, move |run| {
        run_once::said_yes(run, &ticket, apart)
    })
    .await
}

/// The person said yes to the entry they were shown: it is judged again, and one that moved refuses.
#[tauri::command]
pub async fn plugin_entry_yes(
    window: tauri::WebviewWindow,
    approved: tauri::State<'_, Approved>,
    id: String,
    args: serde_json::Value,
    hand: writing::HandAt,
) -> crate::Answer<serde_json::Value> {
    use tauri::Manager;
    crate::plugins::kept::from_window::only(&window, "main")?;
    let app = window.app_handle().clone();
    let record = approved
        .record(&id)
        .ok_or_else(|| crate::Refusal::of("gone"))?;
    crate::elsewhere(move || {
        let _asked = crate::UNFINISHED.after();
        let session = app.state::<Mutex<Session>>();
        let method = Method::DocsDeleteEntry;
        let pass = again(&record)(method)?;
        let hand = writing::handed(&app, &pass, Some(&hand));
        writing::call(&session, &pass, method, &args, &hand, &|| false)
            .map(|written| writing::said(&app, &pass, written))
    })
    .await?
    .map_err(|fault| crate::Refusal::of(undone(fault.why)))
}

async fn said_yes<T: Send + 'static>(
    app: tauri::AppHandle,
    approved: &Approved,
    id: &str,
    write: impl FnOnce(&Mutex<Session>, &Installed) -> Result<(bool, T), Refused> + Send + 'static,
) -> crate::Answer<T> {
    use tauri::Manager;
    let record = approved
        .record(id)
        .ok_or_else(|| crate::Refusal::of("gone"))?;
    let window = app.clone();
    let (moved, done) = crate::elsewhere(move || {
        let _asked = crate::UNFINISHED.after();
        let session = app.state::<Mutex<Session>>();
        letting::allowed_now(&session, &record)?;
        write(&session, &record)
    })
    .await?
    .map_err(|why| crate::Refusal::of(undone(why)))?;
    if moved {
        crate::to_window::wrote_beyond(&window);
    }
    Ok(done)
}
