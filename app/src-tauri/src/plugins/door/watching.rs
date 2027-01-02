//! A page watches what it may read, and is told again once it moves.

use std::cell::RefCell;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value};
use tauri::Manager;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;
use tisty_plugin::watching::watched;

use super::pass::again;
use super::patience::patience;
use crate::plugins::Pass;
use crate::plugins::asking::writing::HandAt;
use crate::plugins::calls::live::{Told, whole};
use crate::plugins::door::bridge::answered;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::calls::{Calls, until_free};
use crate::plugins::kept::watches::{Key, Watch, Watches};
use crate::{Session, held};

pub const LONGEST_ARGS: usize = 100_000;

fn key_of(window: &tauri::WebviewWindow, plugin: String, watch: String) -> Key {
    Key {
        window: window.label().to_owned(),
        plugin,
        watch,
    }
}

fn watch_of(
    record: &Installed,
    method: &str,
    args: Value,
) -> Result<(Watch, Vec<&'static str>), Fault> {
    let method = Method::named(method).ok_or(Refused::Unfit)?;
    let how = watched(method).ok_or(Refused::Unfit)?;
    again(record)(method)?;
    let mut args = match args {
        Value::Null => Map::new(),
        Value::Object(args) => args,
        _ => return Err(Fault::invalid("args")),
    };
    if args.remove("after").is_some_and(|after| !after.is_null()) {
        return Err(Fault::invalid("after"));
    }
    // What is outside Tisty changes without Tisty hearing of it, so the page would wait for nothing.
    if args.get("of").is_some_and(|of| of.get("place").is_some()) {
        return Err(Refused::Unfit.into());
    }
    let args = Value::Object(args);
    if args.to_string().len() > LONGEST_ARGS {
        return Err(Refused::TooBig.into());
    }
    let watch = Watch {
        method,
        args,
        grows: how.grows,
        heard: Mutex::default(),
    };
    Ok((watch, how.wakes))
}

/// Begins to watch for a page. It answers what has to move for the page to be told again.
#[tauri::command(async)]
pub fn plugin_watch(
    window: tauri::WebviewWindow,
    watches: tauri::State<'_, Watches>,
    approved: tauri::State<'_, Approved>,
    id: String,
    watch: String,
    method: String,
    args: Value,
) -> Result<Vec<&'static str>, Fault> {
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    let (watch_kept, wakes) = watch_of(&record, &method, args)?;
    watches.begin(key_of(&window, id, watch), watch_kept)?;
    Ok(wakes)
}

#[tauri::command(async)]
pub fn plugin_unwatch(
    window: tauri::WebviewWindow,
    watches: tauri::State<'_, Watches>,
    id: String,
    watch: String,
) {
    let gone = key_of(&window, id, watch);
    watches.end(|key| *key == gone);
}

/// Whether what it watches may still be read, answered at once whatever else it is reading.
#[tauri::command(async)]
pub fn plugin_watch_judged(
    window: tauri::WebviewWindow,
    watches: tauri::State<'_, Watches>,
    approved: tauri::State<'_, Approved>,
    id: String,
    watch: String,
) -> Result<(), Fault> {
    let key = key_of(&window, id, watch);
    let kept = watches.kept(&key).ok_or(Refused::Stopped)?;
    let record = approved.record(&key.plugin).ok_or(Refused::Stopped)?;
    again(&record)(kept.method)?;
    Ok(())
}

/// What a page watches as it stands now, or nothing when it is what it heard last. With `afresh`, whatever it heard.
#[tauri::command]
pub async fn plugin_watched(
    window: tauri::WebviewWindow,
    calls: tauri::State<'_, Calls>,
    id: String,
    watch: String,
    call: String,
    afresh: bool,
) -> Result<Option<Told>, Fault> {
    let app = window.app_handle();
    let key = key_of(&window, id, watch);
    let kept = app.state::<Watches>().kept(&key).ok_or(Refused::Stopped)?;
    let record = app
        .state::<Approved>()
        .record(&key.plugin)
        .ok_or(Refused::Stopped)?;
    again(&record)(kept.method)?;
    let record = Arc::new(record);
    // As long as the same read asked for by itself: to watch is neither faster nor slower.
    let wait = patience(kept.method);
    until_free(&calls, (&key.plugin, &call), wait, |ticket| {
        let (app, label) = (app.clone(), key.window.clone());
        let (record, kept) = (Arc::clone(&record), Arc::clone(&kept));
        let work = tauri::async_runtime::spawn_blocking(move || {
            let asked = RefCell::new(vec![again(&record)(kept.method)?]);
            let one = |method: Method, args: &Value| {
                let pass = again(&record)(method)?;
                let said = answered(&app, &label, &pass, by_itself(method, args), None, &ticket);
                asked.borrow_mut().push(pass);
                said
            };
            let session = app.state::<Mutex<Session>>();
            let now = || Arc::clone(&held(&session).state);
            let value = whole(kept.method, &kept.args, &one, &now);
            // Judged last of all, however long it took to gather.
            let approved = app.state::<Approved>();
            if ticket.stopped() {
                return Err(Refused::Cancelled.into());
            }
            if !all_stand(&asked.borrow(), &approved) {
                return Err(cut_off(approved.record(&record.id).as_ref(), kept.method).into());
            }
            Ok(kept.news(value?, afresh))
        });
        async { work.await.map_err(|_| Refused::Failed)? }
    })
    .await
}

/// Nobody pressed for it, the first time or any other: a page watches, and Tisty reads.
fn by_itself(method: Method, args: &Value) -> (Method, &Value, Option<&HandAt>) {
    (method, args, None)
}

/// It is told as one answer, so what any of its reads leaned on holds it.
fn all_stand(asked: &[Pass], approved: &Approved) -> bool {
    asked.iter().all(|pass| pass.stands(approved))
}

/// What it may read changed while it was read: over when it may no longer, and read again when it still may, or may less.
fn cut_off(now: Option<&Installed>, method: Method) -> Refused {
    let Some(now) = now else {
        return Refused::Stopped;
    };
    again(now)(method).err().unwrap_or(Refused::Busy)
}

#[cfg(test)]
#[path = "watching_test.rs"]
mod tests;
