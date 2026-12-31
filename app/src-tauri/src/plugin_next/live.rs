use std::collections::{BTreeSet, HashMap};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager};
use tisty_core::State;
use tisty_core::api::documents::docs::print_of_text;
use tisty_core::event::{Layer, OWN, Written};
use tisty_plugin::bridge::{Method, holds};
use tisty_plugin::calls::live::LiveKind;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;
use tisty_plugin::watching::{
    DOCS, HISTORY, LINKS, REACH, REVIEWS, SETTINGS, STORE, SYNC, TASKS, watched,
};

use super::{Asked, history, reviews};
use crate::plugin_bridge::{Calls, answered, lacks, patience, until_free};
use crate::plugin_docs::HandAt;
use crate::plugin_events::{self, Stands};
use crate::plugins::door::reach::doc_within;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::synced::whose;
use crate::plugins::running::settings;
use crate::to_window::{Moved, ToWindow};
use crate::{Session, held};

pub const MOST_OF_A_PLUGIN: usize = 64;
pub const LONGEST_ARGS: usize = 100_000;
// With what the window adds to the drawn ones, still under the 32 million characters an answer may have.
const LONGEST_WHOLE: usize = 24_000_000;
// Read again from the start when something moved between two of its pages.
const MOST_TRIES: usize = 3;

type Print = [u8; 32];

/// What a page heard last, so it is told only of what is not that. Never the words themselves.
struct Heard {
    whole: Print,
    items: Option<Vec<Print>>,
}

struct Watch {
    method: Method,
    args: Value,
    grows: bool,
    heard: Mutex<Option<Heard>>,
}

#[derive(PartialEq, Eq, Hash, Clone)]
struct Key {
    window: String,
    plugin: String,
    watch: String,
}

/// What the pages of every window watch. With nothing in it, no change costs anything.
#[derive(Default)]
pub struct Watches {
    all: Mutex<HashMap<Key, Arc<Watch>>>,
    any: AtomicBool,
    links: Mutex<HashMap<String, u8>>,
}

// One reading of the links may have been under way when it was saved, and the next one has it.
const LINKS_AFTER: u8 = 2;

impl Watches {
    fn open(&self) -> MutexGuard<'_, HashMap<Key, Arc<Watch>>> {
        self.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn any(&self) -> bool {
        self.any.load(Ordering::Acquire)
    }

    fn begin(&self, key: Key, watch: Watch) -> Result<(), Refused> {
        let mut all = self.open();
        if all.contains_key(&key) {
            return Err(Refused::Invalid);
        }
        if all.keys().filter(|one| one.plugin == key.plugin).count() >= MOST_OF_A_PLUGIN {
            return Err(Refused::Full);
        }
        self.owes_links(&key.plugin);
        all.insert(key, Arc::new(watch));
        self.any.store(true, Ordering::Release);
        Ok(())
    }

    fn kept(&self, key: &Key) -> Option<Arc<Watch>> {
        self.open().get(key).cloned()
    }

    fn plugins(&self) -> BTreeSet<String> {
        self.open().keys().map(|key| key.plugin.clone()).collect()
    }

    fn end(&self, gone: impl Fn(&Key) -> bool) {
        let mut all = self.open();
        all.retain(|key, _| !gone(key));
        self.any.store(!all.is_empty(), Ordering::Release);
        self.links()
            .retain(|id, _| all.keys().any(|key| key.plugin == *id));
    }

    fn links(&self) -> MutexGuard<'_, HashMap<String, u8>> {
        self.links.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn owes_links(&self, plugin: &str) {
        self.links().insert(plugin.to_owned(), LINKS_AFTER);
    }

    fn links_owed(&self) -> Vec<String> {
        let mut owed = self.links();
        let now = owed.keys().cloned().collect();
        owed.retain(|_, left| {
            *left -= 1;
            *left > 0
        });
        now
    }

    pub fn forget(&self, window: &str) {
        self.end(|key| key.window == window);
    }
}

pub fn wanted(app: &AppHandle) -> bool {
    app.try_state::<Watches>()
        .is_some_and(|watches| watches.any())
}

/// Says that something of `area`, the first word of the calls that write it, is no longer as it was. With a plugin, only its own.
pub fn moved(app: &AppHandle, area: &'static str, plugin: Option<&str>) {
    if wanted(app) {
        let plugin = plugin.map(str::to_owned);
        let _ = ToWindow::PluginMoved(Moved { area, plugin }).everywhere(app);
    }
}

/// Says to each plugin that watches that what it reaches was saved, and to no other that anything was. False when it is to be said again.
pub fn tells(
    app: &AppHandle,
    written: &Written,
    before: &Stands,
    states: (&State, &State),
) -> bool {
    let Some(watches) = app.try_state::<Watches>().filter(|all| all.any()) else {
        return true;
    };
    let now = plugin_events::stands(states.1);
    let approved = app.state::<Approved>();
    // What the person lets plugins see of a type of document is of no layer, and reaches them all.
    let judged = plugin_events::types_judged(states);
    let waits = waits_moved(states);
    let paths = held(&app.state::<Mutex<Session>>()).paths.clone();
    let told: Vec<(String, Vec<&'static str>)> = watches
        .plugins()
        .into_iter()
        .filter_map(|id| {
            let record = approved.record(&id)?;
            let layers = plugin_events::touched(&record, written, (before, &now), states);
            let mut areas: Vec<_> = layers.into_iter().map(Layer::name).collect();
            areas.extend(judged.then_some(REACH));
            areas.extend(settings::moved(&paths, states, &record).then_some(SETTINGS));
            areas.extend(kept_moved(states, &record).then_some(STORE));
            let papers = |permission| papers_moved(&record, permission, written, states);
            areas.extend(papers(history::READ).then_some(HISTORY));
            let reviews = waits && holds(&record, reviews::READ)
                || reviews::OF_ITS_OWN.into_iter().any(papers);
            areas.extend(reviews.then_some(REVIEWS));
            (!areas.is_empty()).then_some((id, areas))
        })
        .collect();
    // Read again only once the session they read from holds it too.
    if !told.is_empty() && caught_up(&app.state::<Mutex<Session>>()).is_err() {
        return false;
    }
    for (id, areas) in told {
        watches.owes_links(&id);
        for area in areas {
            moved(app, area, Some(&id));
        }
    }
    true
}

/// Whether what a plugin keeps on every computer is no longer as it was, whoever wrote it and wherever.
fn kept_moved((was, now): (&State, &State), record: &Installed) -> bool {
    let whose = whose(record);
    was.plugin_data.drawer(&whose, OWN) != now.plugin_data.drawer(&whose, OWN)
}

/// Whether a document was written that a permission of its own reaches: who holds it may not read documents, and is told of
/// none. Too much here only reads again, and the page hears nothing when it is as it was.
fn papers_moved(
    record: &Installed,
    permission: &str,
    written: &Written,
    (was, now): (&State, &State),
) -> bool {
    let within = |state: &State| {
        let mut docs = written.docs.iter().filter_map(|id| state.docs.get(id));
        docs.any(|kept| doc_within(state, record, kept, permission))
    };
    holds(record, permission)
        && (written.unread || !written.folders.is_empty() || within(was) || within(now))
}

/// Whether what agents ask to change or to make is no longer what it was: what plugins propose is in no log.
fn waits_moved((was, now): (&State, &State)) -> bool {
    (&was.proposals, &was.drafts) != (&now.proposals, &now.drafts)
}

/// The links were read again. Only who was told of a save since may find others in them.
pub fn linked(app: &AppHandle) {
    let Some(watches) = app.try_state::<Watches>() else {
        return;
    };
    for id in watches.links_owed() {
        moved(app, LINKS, Some(&id));
    }
}

/// What some answers are made with and no event says: the day, how this computer syncs, and who draws which blocks.
#[derive(Clone, PartialEq)]
struct Around {
    day: jiff::civil::Date,
    sync: Option<tisty_core::config::Sync>,
    diagrams: Option<String>,
    drawers: crate::plugins::kept::drawers::Chosen,
}

#[derive(Default)]
pub struct Surroundings(Option<Around>);

impl Surroundings {
    fn moved(&mut self, now: Option<Around>) -> Vec<&'static str> {
        let was = std::mem::replace(&mut self.0, now.clone());
        let Some(now) = now else {
            return Vec::new();
        };
        // The first look comes after the first read, so all is read once more.
        let differs =
            |of: fn(&Around, &Around) -> bool| was.as_ref().is_none_or(|was| of(was, &now));
        let mut areas = Vec::new();
        if differs(|was, now| was.day != now.day) {
            areas.push(TASKS);
        }
        if differs(|was, now| {
            was.day != now.day || was.diagrams != now.diagrams || was.drawers != now.drawers
        }) {
            areas.push(DOCS);
        }
        if differs(|was, now| was.sync != now.sync) {
            areas.push(SYNC);
        }
        areas
    }

    pub fn look(&mut self, app: &AppHandle) {
        let now = wanted(app).then(|| {
            let session = app.state::<Mutex<Session>>();
            let session = held(&session);
            Around {
                day: crate::today(),
                sync: session.config.sync.clone(),
                diagrams: session.config.plugins_mermaid.clone(),
                drawers: crate::plugins::kept::drawers::Chosen::read(&session.paths.private()),
            }
        });
        for area in self.moved(now) {
            moved(app, area, None);
        }
    }
}

/// The page watches through its own window, which alone knows when it is gone: nothing gets here by itself.
pub fn answer(_: &Asked<'_>) -> Result<Value, Fault> {
    Err(Refused::Unknown.into())
}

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
    if let Some(lacks) = lacks::person(record, method) {
        return Err(Refused::Lacks(lacks).into());
    }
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
    match lacks::person(&record, kept.method) {
        Some(lacks) => Err(Refused::Lacks(lacks).into()),
        None => Ok(()),
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Told {
    pub kind: LiveKind,
    pub value: Value,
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
    if let Some(lacks) = lacks::person(&record, kept.method) {
        return Err(Refused::Lacks(lacks).into());
    }
    let record = Arc::new(record);
    // As long as the same read asked for by itself: to watch is neither faster nor slower.
    let wait = patience(kept.method);
    until_free(&calls, (&key.plugin, &call), wait, |ticket| {
        let (app, label) = (app.clone(), key.window.clone());
        let (record, kept) = (Arc::clone(&record), Arc::clone(&kept));
        let work = tauri::async_runtime::spawn_blocking(move || {
            let one = |method: Method, args: &Value| {
                answered(
                    &app,
                    &label,
                    &record,
                    by_itself(method, args),
                    None,
                    &ticket,
                )
            };
            let session = app.state::<Mutex<Session>>();
            let now = || Arc::clone(&held(&session).state);
            let value = whole(kept.method, &kept.args, &one, &now);
            // Judged last of all, however long it took to gather.
            let approved = app.state::<Approved>();
            if ticket.stopped() {
                return Err(Refused::Cancelled.into());
            }
            if !approved.stands(&record, kept.method) {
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

/// What it may read changed while it was read: over when it may no longer, and read again when it still may, or may less.
fn cut_off(now: Option<&Installed>, method: Method) -> Refused {
    let Some(now) = now else {
        return Refused::Stopped;
    };
    lacks::person(now, method).map_or(Refused::Busy, Refused::Lacks)
}

type One<'a> = &'a dyn Fn(Method, &Value) -> Result<Value, Fault>;
type Now<'a> = &'a dyn Fn() -> Arc<State>;

fn whole(method: Method, args: &Value, one: One<'_>, now: Now<'_>) -> Result<Value, Fault> {
    for _ in 0..MOST_TRIES {
        match gathered(method, args, one, now) {
            Err(fault) if fault.why == Refused::Changed => {}
            ended => return ended,
        }
    }
    Err(Refused::Busy.into())
}

/// Every page of an answer as one, all of them of the same moment, or `Changed` when something moved between two.
fn gathered(method: Method, args: &Value, one: One<'_>, now: Now<'_>) -> Result<Value, Fault> {
    let mut args = args.clone();
    let id = args["id"].clone();
    let print =
        || Ok::<_, Fault>(one(Method::DocsListEntries, &json!({ "id": id }))?["print"].take());
    // What it draws is what the document says now, whatever it said when the page began to watch.
    if method == Method::DocsDraw {
        args["print"] = print()?;
    }
    let stood = now();
    let mut said = one(method, &args)?;
    let mut size = length(&said);
    let mut paged = false;
    while let Some(next) = said
        .get_mut("next")
        .map(Value::take)
        .filter(|next| !next.is_null())
    {
        paged = true;
        if args["after"] == next {
            return Err(Refused::Failed.into());
        }
        args["after"] = next;
        let more = one(method, &args)?;
        size += length(&more);
        if size > LONGEST_WHOLE {
            return Err(Refused::TooBig.into());
        }
        joined(&mut said, more)?;
    }
    if !paged {
        return Ok(said);
    }
    if !Arc::ptr_eq(&stood, &now()) {
        return Err(Refused::Changed.into());
    }
    if method == Method::DocsGet {
        let words = said["body"]["text"].as_str().unwrap_or_default();
        let named = Value::String(print_of_text(words));
        if named != print()? {
            return Err(Refused::Changed.into());
        }
        said["body"]["cut"] = json!(false);
        said["print"] = named;
    }
    Ok(said)
}

fn joined(said: &mut Value, mut more: Value) -> Result<(), Fault> {
    // The document says something else than on the page before.
    if said.get("print").is_some() && said["body"].is_null() && said["print"] != more["print"] {
        return Err(Refused::Changed.into());
    }
    for held in ["items", "apart"] {
        if let (Some(all), Value::Array(fresh)) = (
            said.get_mut(held).and_then(Value::as_array_mut),
            more[held].take(),
        ) {
            all.extend(fresh);
        }
    }
    if let (Some(Value::String(words)), Some(fresh)) = (
        said.pointer_mut("/body/text"),
        more["body"]["text"].as_str(),
    ) {
        words.push_str(fresh);
    }
    if let (Some(covered), Some(fresh)) = (
        said.get("veiled").and_then(Value::as_u64),
        more["veiled"].as_u64(),
    ) {
        said["veiled"] = json!(covered + fresh);
    }
    if let Some(next) = more.get_mut("next") {
        said["next"] = next.take();
    }
    Ok(())
}

struct Weighed {
    print: Sha256,
    long: usize,
}

impl Write for Weighed {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.print.update(bytes);
        self.long += bytes.len();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn weighed(said: &Value) -> Weighed {
    let mut all = Weighed {
        print: Sha256::new(),
        long: 0,
    };
    // Nothing it writes to can fail, and what a value holds is always JSON.
    let _ = serde_json::to_writer(&mut all, said);
    all
}

fn length(said: &Value) -> usize {
    weighed(said).long
}

fn print_of(said: &Value) -> Print {
    weighed(said).print.finalize().into()
}

impl Watch {
    fn told(&self) -> MutexGuard<'_, Option<Heard>> {
        self.heard.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn news(&self, mut value: Value, afresh: bool) -> Option<Told> {
        let items = value["items"].as_array().filter(|_| self.grows);
        let now = Heard {
            whole: print_of(&value),
            items: items.map(|all| all.iter().map(print_of).collect()),
        };
        let was = self.told().take().filter(|_| !afresh);
        let same = was.as_ref().is_some_and(|was| was.whole == now.whole);
        let since = was.and_then(|was| was.items).zip(now.items.as_ref());
        let fresh: Option<Vec<bool>> =
            since
                .filter(|(was, now)| was.len() <= now.len())
                .map(|(was, now)| {
                    let each = now.iter().enumerate();
                    each.map(|(nth, one)| was.get(nth) != Some(one)).collect()
                });
        *self.told() = Some(now);
        if same {
            return None;
        }
        let Some(fresh) = fresh else {
            return Some(Told {
                kind: LiveKind::Whole,
                value,
            });
        };
        if let Some(items) = value["items"].as_array_mut() {
            let mut nth = fresh.into_iter();
            items.retain(|_| nth.next().unwrap_or(true));
        }
        Some(Told {
            kind: LiveKind::More,
            value,
        })
    }
}

#[cfg(test)]
#[path = "live_test.rs"]
mod tests;
