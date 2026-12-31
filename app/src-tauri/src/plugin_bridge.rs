use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use serde::Serialize;
use serde_json::Value;
use tisty_core::Paths;
use tisty_core::api::documents::docs::print_of_text;
use tisty_core::api::documents::policy::{self, Index, Plugins};
use tisty_core::api::links::{brainstorm, brainsty};
use tisty_core::api::tasks::seats::standing_here;
use tisty_core::api::tasks::task_docs;
use tisty_core::model::{FolderId, Kept};
use tisty_core::{State, Task};
use tisty_plugin::api::SERVED;
use tisty_plugin::bridge::{
    Kind, LINKED, Method, Seen, Target, holds, reaches, reaches_root, unlocks,
};
use tisty_plugin::calls::computer::{PlatformListWsl, SyncCheck, SyncMode, SyncState};
pub use tisty_plugin::calls::docs::{Body, DocCard, DocRead, LONGEST_BODY};
use tisty_plugin::calls::docs::{DocsGet, DocsList, DocsListFolders, MarkedIdea};
use tisty_plugin::calls::linked::{LinkedAsk, LinkedCheck, LinkedGet, LinkedListArgs};
use tisty_plugin::calls::links::{LinksGetCard, LinksGetNetwork};
use tisty_plugin::calls::own::SettingsGet;
use tisty_plugin::calls::tasks::{
    StepCard, TaskCard, TaskRead, TasksGet, TasksList, TasksListLists,
};
pub use tisty_plugin::calls::{Fault, Listed, Refused};
use tisty_plugin::calls::{Mark, Text};
use tisty_plugin::manifest::Root;
use tisty_plugin::record::{Installed, Standing};

use crate::plugin_capture::Captures;
use crate::plugin_docs::HandAt;
use crate::plugin_journal::hand_named;
use crate::plugin_letting;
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
mod fields;
#[path = "plugin_bridge_files.rs"]
pub mod files;
#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugin_bridge_folders.rs"]
pub mod folders;
#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugin_bridge_hidden.rs"]
pub mod hidden;
#[path = "plugin_bridge_lacks.rs"]
pub(crate) mod lacks;
#[path = "plugin_bridge_led.rs"]
mod led;
#[path = "plugin_bridge_linked.rs"]
mod linked;
#[path = "plugin_bridge_links.rs"]
mod links;
#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugin_bridge_listing.rs"]
mod listing;
// What a plugin sends off this computer, kept here so only the bridge can call it.
#[path = "plugin_bridge_marks.rs"]
mod marks;
#[path = "plugin_bridge_net.rs"]
pub(crate) mod net;
#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugin_bridge_network.rs"]
mod network;
#[path = "plugin_bridge_notices.rs"]
mod notices;
#[path = "plugin_bridge_own_folders.rs"]
pub(crate) mod own_folders;
#[path = "plugin_bridge_process.rs"]
pub mod process;
#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugin_bridge_promised.rs"]
pub mod promised;
#[path = "plugin_bridge_proposed.rs"]
pub mod proposed;
#[path = "plugin_bridge_search.rs"]
mod search;
#[path = "plugin_bridge_why.rs"]
pub mod why;
#[path = "plugin_bridge_words.rs"]
pub(crate) mod words;

use cards::task_card;
use words::Words;
pub use words::{class_kept, own_kinds};

pub(crate) use agents::undone;
pub use asked::Approval;
pub use calls::{Calls, Ticket};
#[cfg(test)]
pub use calls::{MOST_EARLY, MOST_RUNNING};
#[cfg(any(test, tisty_flag = "plugin_api_next"))]
pub use calls::{patience, until_free};
pub use lacks::FolderKept;
use lacks::{Doors, Lacks};
#[allow(unused_imports, reason = "Windows brings a press back by an address")]
pub use notices::pressed as notice_pressed;
pub use notices::{Pressed as NoticePressed, gone as notices_gone, told as notices_told};

/// The first of these patterns that names nothing on this computer but Tisty's own folders.
pub fn only_own(named: &[String]) -> Option<String> {
    linked::with_bases_here(|bases| {
        let own = |one: &&String| tisty_plugin::targets::only_own(one, bases);
        named.iter().find(own).cloned()
    })
}

pub fn linked_approved(record: &Installed) -> Vec<Approval> {
    linked::with_bases_here(|bases| asked::approved(record, bases))
}

// In one answer; what is left out is said with `next`, never dropped in silence.
pub const MOST_ITEMS: usize = 500;

#[derive(Default)]
pub struct Approved {
    open: RwLock<HashMap<String, Installed>>,
    // The ones a list Tisty read anew closed: the person closes theirs one by one, before any list.
    fell: Mutex<BTreeSet<String>>,
}

impl Approved {
    // What the window opened is all the bridge answers for: a plugin no longer listed is closed.
    pub fn keep(&self, records: impl IntoIterator<Item = Installed>) {
        let fresh: HashMap<_, _> = records
            .into_iter()
            .filter(|record| record.standing(SERVED) == Standing::Ready)
            .map(|record| (record.id.clone(), record))
            .collect();
        let mut open = self.open.write().unwrap_or_else(PoisonError::into_inner);
        let mut fell = self.fell.lock().unwrap_or_else(PoisonError::into_inner);
        fell.extend(open.keys().cloned());
        fell.retain(|id| !fresh.contains_key(id));
        *open = fresh;
    }

    pub fn fell(&self, id: &str) -> bool {
        self.fell
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(id)
    }

    pub fn hearing(&self, kind: &str) -> Vec<Installed> {
        self.open
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .filter(|record| {
                crate::plugin_open::heard(record)
                    .iter()
                    .any(|one| one == kind)
            })
            .cloned()
            .collect()
    }

    #[cfg(test)]
    pub fn open(&self, record: Installed) -> bool {
        if record.standing(SERVED) != Standing::Ready {
            return false;
        }
        self.open
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(record.id.clone(), record);
        true
    }

    pub fn renew(&self, record: Installed) {
        if record.standing(SERVED) != Standing::Ready {
            return self.close(&record.id);
        }
        let mut open = self.open.write().unwrap_or_else(PoisonError::into_inner);
        match open.get_mut(&record.id) {
            Some(kept) if record.is_as_judged(kept) => *kept = record,
            // Another package or level than the one judged when it opened: it waits to be judged again.
            Some(_) => drop(open.remove(&record.id)),
            None => {}
        }
    }

    // Whether a call let in with `record` still may go on: its plugin open, and what `method` needs granted as it was.
    pub fn stands(&self, record: &Installed, method: Method) -> bool {
        let of = |one: &Installed| {
            let its = one.granted.iter().filter(|it| match method {
                Method::LinkedAsk | Method::LinkedCheck => LINKED.contains(&it.id.as_str()),
                _ => {
                    it.id == method.permission()
                        || method.beside().contains(&it.id.as_str())
                        || method.also() == Some(it.id.as_str())
                        || (method == Method::DocsMoveEntry
                            && it.id == crate::plugin_tasks::PERMISSION)
                }
            });
            its.cloned().collect::<Vec<_>>()
        };
        // A call of the next minor may lean on more than what opened it, as what it names or watches: any taken back ends it.
        let given = |now: &Installed| match method {
            Method::Next(_) => record.granted.iter().all(|one| now.granted.contains(one)),
            _ => of(now) == of(record),
        };
        // What more it reads of came only with these: one given meanwhile ends nothing, and one taken back does.
        let read = |now: &Installed| {
            let mut all = record.granted.iter();
            all.all(|one| !tells_of(method).contains(&one.id.as_str()) || now.granted.contains(one))
        };
        // A file approved meanwhile ends nothing; one taken back does.
        let files = |now: &Installed| {
            !method.permission().starts_with("linked.")
                || record.linked.iter().all(|one| now.linked.contains(one))
        };
        self.open
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&record.id)
            .is_some_and(|now| now.print == record.print && given(now) && read(now) && files(now))
    }

    // What changed in Settings while the packages were being read stands over what was read before. Read with the lock
    // held, so whoever writes a record after this one is read renews it after this too.
    pub fn catch_up(&self, read: impl Fn(&Installed) -> Option<Installed>) {
        let mut open = self.open.write().unwrap_or_else(PoisonError::into_inner);
        let mut fell = self.fell.lock().unwrap_or_else(PoisonError::into_inner);
        open.retain(|id, kept| match read(kept) {
            Some(now) if now.is_as_judged(kept) => {
                let ready = now.standing(SERVED) == Standing::Ready;
                *kept = now;
                ready
            }
            _ => {
                fell.insert(id.clone());
                false
            }
        });
    }

    /// The ones open now, Tisty's own among them.
    pub fn open_now(&self) -> Vec<String> {
        self.open
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .keys()
            .cloned()
            .collect()
    }

    // Every plugin but Tisty's own leaves at once; their ids tell the frames and the window what to let go of.
    pub fn close_community(&self) -> Vec<String> {
        let mut open = self.open.write().unwrap_or_else(PoisonError::into_inner);
        let mut closed: Vec<String> = open
            .extract_if(|_, record| !record.is_official())
            .map(|(id, _)| id)
            .collect();
        closed.sort();
        closed
    }

    pub fn close(&self, id: &str) {
        self.open
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
    }

    pub fn records(&self) -> Vec<Installed> {
        self.open
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .cloned()
            .collect()
    }

    pub fn record(&self, id: &str) -> Option<Installed> {
        self.open
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(id)
            .cloned()
    }
}

fn listed<T, C>(
    mut found: impl Iterator<Item = T>,
    id: impl Fn(&T) -> String,
    card: impl Fn(T) -> C,
) -> Listed<C> {
    let mut last = None;
    let items: Vec<C> = found
        .by_ref()
        .take(MOST_ITEMS)
        .map(|one| {
            last = Some(id(&one));
            card(one)
        })
        .collect();
    let next = last.filter(|_| found.next().is_some());
    Listed { items, next }
}

pub(crate) fn list_of(task: &Task) -> Option<String> {
    task.list.map(|list| list.to_string())
}

pub(crate) fn task_reached(record: &Installed, task: &Task) -> bool {
    !task.folded() && task_within(record, task)
}

/// Named by its id: a copy shown inside its twin is in no list, and still answers to its own.
pub(crate) fn task_within(record: &Installed, task: &Task) -> bool {
    let list = list_of(task);
    !task.put_away()
        && reaches(
            record,
            "tasks.read",
            Target::Task {
                list: list.as_deref(),
            },
        )
}

pub(crate) fn folders_up(state: &State, from: Option<FolderId>) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = from;
    while let Some(id) = at {
        if out.len() > state.folders.len() {
            break;
        }
        out.push(id.to_string());
        at = state.folders.get(&id).and_then(|folder| folder.parent);
    }
    out
}

#[derive(Debug, PartialEq, Eq)]
struct Ruled {
    seen: Seen,
    types: Vec<String>,
}

impl Ruled {
    fn kind(&self) -> Kind<'_> {
        Kind {
            seen: self.seen,
            types: &self.types,
        }
    }
}

fn ruled_for(state: &State, plugin: &str, kept: &Kept) -> Ruled {
    let class = policy::class_unread(state, kept);
    let types = || policy::marked::types_of(state, kept, class);
    let (seen, types) = match policy::marked::held_unread(state, kept, class).plugins {
        Plugins::Visible => (Seen::Visible, types()),
        Plugins::Hidden => (Seen::Hidden, Vec::new()),
        Plugins::Own => {
            let mut by = policy::marked::kept_by(state, kept, class);
            let any = !by.is_empty();
            by.retain(|kind| kind.split_once('/').is_none_or(|(id, _)| id != plugin));
            match any && by.is_empty() {
                true => (Seen::Visible, types()),
                false => (Seen::Own, by),
            }
        }
    };
    Ruled { seen, types }
}

pub(crate) fn linked_to(paths: &Paths, doc: &str) -> bool {
    let here = tisty_core::machine::here().unwrap_or_default();
    led::names(&paths.private(), &here, doc)
}

pub(crate) fn kept_from_plugins(
    root: &std::path::Path,
    state: &State,
    plugin: &str,
    kept: &Kept,
) -> bool {
    shut_to_plugins(state, plugin, kept)
        || tisty_core::api::syncing::agents::owns(root, state, kept)
}

pub(crate) fn doc_named<'a>(state: &'a State, id: &str) -> Option<&'a Kept> {
    state.papers().find(|kept| kept.file == id)
}

pub(crate) fn shut_to_plugins(state: &State, plugin: &str, kept: &Kept) -> bool {
    policy::floor(policy::class_unread(state, kept)).plugins != Plugins::Visible
        || ruled_for(state, plugin, kept).seen != Seen::Visible
}

pub(crate) fn doc_reached(state: &State, record: &Installed, kept: &Kept) -> bool {
    doc_within(state, record, kept, "docs.read")
}

pub(crate) fn doc_writable(state: &State, record: &Installed, kept: &Kept) -> bool {
    doc_within(state, record, kept, "docs.write")
}

pub(crate) fn doc_within(state: &State, record: &Installed, kept: &Kept, permission: &str) -> bool {
    let held_back = held_back(record, || put_away(state, kept));
    doc_judged(state, record, kept, permission, held_back)
}

fn put_away(state: &State, kept: &Kept) -> bool {
    state.shut(kept.id) || state.held_away(kept)
}

// Never asked for one let see them anyway: to tell a document is put away may walk every task.
fn held_back(record: &Installed, away: impl FnOnce() -> bool) -> bool {
    !unlocks(record) && away()
}

pub(crate) fn doc_judged(
    state: &State,
    record: &Installed,
    kept: &Kept,
    permission: &str,
    held_back: bool,
) -> bool {
    let folders = folders_up(state, kept.folder);
    let ruled = ruled_for(state, &record.id, kept);
    reaches(
        record,
        permission,
        Target::Doc {
            folders: &folders,
            root: reaches_root(record, permission)
                .then(|| own_root(state, kept))
                .flatten(),
            held_back,
            kind: ruled.kind(),
        },
    )
}

// Asked each time of the folders as they stand: a folder someone names AGENTS is not one, and the ids are this computer's.
fn own_root(state: &State, kept: &Kept) -> Option<Root> {
    tisty_core::api::syncing::agents::holds(state, kept).then_some(Root::Agents)
}

fn doc_card(state: &State, record: &Installed, kept: &Kept) -> DocCard {
    let above = kept.page_of.and_then(|up| state.docs.get(&up));
    let reached = above.filter(|up| doc_reached(state, record, up));
    DocCard {
        id: kept.file.clone(),
        title: kept.title.clone(),
        folder: kept.folder.map(|folder| folder.to_string()),
        page_of: reached.map(|up| up.file.clone()),
        kind: cards::kind(state, record, kept),
        tags: kept.tags.iter().map(ToString::to_string).collect(),
        language: kept.lang.clone(),
        created_at: kept.made.map(|at| at.to_string()),
        changed_at: kept.wrote.map(|at| at.to_string()),
        locked: state.shut(kept.id),
        archived: state.held_away(kept),
        flagged: kept.flagged.is_some(),
    }
}

fn cut(text: String) -> Body {
    cut_at(text, LONGEST_BODY)
}

pub(crate) fn cut_at(text: String, longest: usize) -> Body {
    match text.char_indices().nth(longest) {
        Some((at, _)) => Body {
            text: text[..at].to_owned(),
            cut: true,
        },
        None => Body { text, cut: false },
    }
}

fn cut_from(whole: &str, from: usize) -> (Body, Option<String>) {
    let start = whole
        .char_indices()
        .nth(from)
        .map_or(whole.len(), |(at, _)| at);
    let body = cut(whole[start..].to_owned());
    let next = body.cut.then(|| Mark(from + LONGEST_BODY).to_string());
    (body, next)
}

fn read_whole(docs: &Path, file: &str, words: Option<&Words<'_>>) -> Result<String, Fault> {
    let coming = || words.is_some_and(|words| words.coming(file));
    tisty_session::reading::doc(docs, file, coming).map_err(why::told)
}

pub(crate) fn text_arg<'a>(args: &'a Value, key: &str) -> Result<Option<&'a str>, Refused> {
    match &args[key] {
        Value::Null => Ok(None),
        Value::String(said) => Ok(Some(said)),
        _ => Err(Refused::Invalid),
    }
}

pub(crate) fn json<T: Serialize>(value: &T) -> Result<Value, Refused> {
    serde_json::to_value(value).map_err(|_| Refused::Invalid)
}

// A node is shown when the plugin reaches its task or document; a tag or a file only beside one.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Sight {
    shown: HashSet<String>,
    known: HashSet<String>,
    without_tags: bool,
    without_files: bool,
}

// An index a step behind may still hold a task or document gone from the state: only a tag or a file passes unknown.
impl Sight {
    pub(crate) fn shows(&self, id: &str) -> bool {
        self.shown.contains(id)
            || (!self.known.contains(id)
                && match id.starts_with('#') {
                    true => !self.without_tags,
                    false => id.contains('/') && !self.without_files,
                })
    }

    pub fn in_the_brain(mut self, docs: &Path, state: &State) -> Self {
        let kept_out = |class: &str| !policy::of(state, class).counts(Index::Brain);
        let mut classes = [policy::DOC, policy::IDEAS]
            .into_iter()
            .chain(policy::marked::chosen(state));
        if !classes.any(kept_out) {
            return self;
        }
        let judged = policy::Classes::read(docs, state);
        for kept in state.docs.values() {
            if self.shown.contains(&kept.file)
                && policy::class_unread(state, kept) != policy::DIARY
                && !judged.policy(state, kept).counts(Index::Brain)
            {
                self.shown.remove(&kept.file);
            }
        }
        self
    }
}

pub fn sight(state: &State, record: &Installed) -> Sight {
    sight_telling(state, record, &|kept| put_away(state, kept))
}

fn sight_telling(state: &State, record: &Installed, away: &dyn Fn(&Kept) -> bool) -> Sight {
    let tasks = state
        .tasks
        .values()
        .map(|task| (task.id.to_string(), task_reached(record, task)));
    let docs = state.docs.values().map(|kept| {
        let shown = state.doc_in_sight(kept)
            && match state.of_a_task(kept) {
                Some(task) => cards::page_reached(state, record, kept, task),
                None => {
                    let held_back = held_back(record, || away(kept));
                    doc_judged(state, record, kept, "docs.read", held_back)
                }
            };
        (kept.file.clone(), shown)
    });
    let mut seen = Sight::default();
    for (id, shown) in tasks.chain(docs) {
        if shown {
            seen.shown.insert(id.clone());
        }
        seen.known.insert(id);
    }
    seen
}

#[derive(Debug)]
pub struct Drawn {
    sight: Sight,
    near: Vec<String>,
    dates: HashMap<String, String>,
    #[cfg(tisty_flag = "plugin_api_next")]
    groups: HashMap<String, tisty_plugin::calls::links::cards::LinkGroup>,
}

impl Drawn {
    fn of(state: &State, record: &Installed, sight: Sight, near: Option<String>) -> Self {
        // As the person's own view does, it starts beside what was touched last, among what the plugin sees.
        let unseen: HashSet<String> = sight.known.difference(&sight.shown).cloned().collect();
        let touched = brainsty::touched_last(state, &unseen);
        #[cfg(not(tisty_flag = "plugin_api_next"))]
        let _ = record;
        Self {
            sight,
            near: near.into_iter().chain(touched).collect(),
            dates: brainsty::dates(state),
            #[cfg(tisty_flag = "plugin_api_next")]
            groups: network::groups(state, record),
        }
    }
}

#[derive(Debug)]
pub enum Planned {
    Ready(Value),
    Task(TaskRead, Option<String>),
    Search(Box<search::Asked>),
    Blocks(Box<blocks::Asked>),
    Doc(DocCard, String, usize, Vec<MarkedIdea>),
    Entries(entries::Asked),
    Draw(draw::Asked),
    Network(Drawn),
    Card(Sight, String),
    Own(String, crate::plugin_own::Asked),
    Settings(Box<Installed>, crate::plugin_settings::Named),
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

/// The permissions that put something in its answer without being asked for to make the call.
fn tells_of(method: Method) -> &'static [&'static str] {
    use tisty_plugin::bridge::{LOCKED, PRIVATE};
    match method {
        Method::TasksGet | Method::TasksSearch => &["docs.read", PRIVATE, LOCKED],
        Method::LinksGetNetwork
        | Method::LinksGetCard
        | Method::LinksGetFile
        | Method::LinksGetPreview => &["tasks.read", "docs.read", PRIVATE, LOCKED],
        _ if matches!(
            method.permission(),
            "docs.read" | "agents.read" | "agents.resolve"
        ) =>
        {
            &[LOCKED]
        }
        _ => &[],
    }
}

fn linked_change(
    args: &Value,
    one: fn(&Value) -> Result<proposed::Asked, Refused>,
) -> Result<Planned, Refused> {
    let mut all = proposed::changes(args, one)?;
    match all.len() {
        1 => Ok(Planned::LinkedPropose(all.remove(0))),
        _ => Ok(Planned::LinkedTogether(all)),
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
            #[cfg_attr(not(tisty_flag = "plugin_api_next"), expect(unused_mut))]
            let mut asked: TasksList = tisty_plugin::calls::read(args)?;
            #[cfg(tisty_flag = "plugin_api_next")]
            let every = narrowed(&mut asked)?;
            let standing = cards::standing(&asked)?;
            let zone = jiff::tz::TimeZone::system();
            let after = asked.after.0.map(|after| after.0);
            let list = asked.list.0.map(|list| list.0);
            let found = state
                .tasks
                .values()
                .take_while(|_| !stopped())
                .filter(|task| after.is_none_or(|at| task.id > at))
                .filter(|task| task_reached(record, task) && standing.holds(task, &zone))
                .filter(|task| list.is_none_or(|asked| task.list == Some(asked)));
            #[cfg(tisty_flag = "plugin_api_next")]
            let found = found.filter(|task| every.holds(state, record, task));
            let cards = listed(
                found,
                |task| task.id.to_string(),
                |task| task_card(state, record, task),
            );
            Ok(Planned::Ready(json(&cards)?))
        }
        Method::TasksGet => {
            let TasksGet { id } = tisty_plugin::calls::read(args)?;
            let id = id.0;
            let task = state
                .tasks
                .get(&id)
                .filter(|task| task_within(record, task))
                .ok_or(Refused::Missing)?;
            let page = task_docs::of(state, id)
                .filter(|kept| cards::page_reached(state, record, kept, id))
                .map(|kept| kept.file.clone());
            let read = TaskRead {
                card: task_card(state, record, task),
                description: task.description.clone(),
                steps: task
                    .steps
                    .iter()
                    .map(|step| StepCard {
                        id: step.id.to_string(),
                        text: step.text.clone(),
                        done: step.done,
                    })
                    .collect(),
                page: None,
                #[cfg(tisty_flag = "plugin_api_next")]
                reminders: cards::rings(task),
                #[cfg(tisty_flag = "plugin_api_next")]
                references: cards::references(state, record, task),
            };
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
            let DocsList { folder, after, .. } = tisty_plugin::calls::read(args)?;
            let folder = folder.0.map(|one| one.0.to_string());
            let after = after
                .0
                .map(|one| one.as_str().parse().map_err(|_| Fault::invalid("after")))
                .transpose()?;
            let found = state
                .papers()
                .take_while(|_| !stopped())
                .filter(|kept| after.is_none_or(|at| kept.id > at))
                .filter(|kept| doc_reached(state, record, kept))
                .filter(|kept| {
                    folder
                        .as_ref()
                        .is_none_or(|asked| folders_up(state, kept.folder).contains(asked))
                });
            let cards = listed(
                found,
                |kept| kept.id.to_string(),
                |kept| doc_card(state, record, kept),
            );
            Ok(Planned::Ready(json(&cards)?))
        }
        Method::DocsGet => {
            let DocsGet { id, after } = tisty_plugin::calls::read(args)?;
            let kept = doc_named(state, id.as_str())
                .filter(|kept| doc_reached(state, record, kept))
                .ok_or(Refused::Missing)?;
            Ok(Planned::Doc(
                doc_card(state, record, kept),
                kept.file.clone(),
                after.0.map_or(0, |after| after.0),
                marks::all(state, record, kept),
            ))
        }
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
            let LinksGetNetwork { near, .. } = tisty_plugin::calls::read(args)?;
            let sight = sight(state, record).in_the_brain(docs, state);
            let near = near.0.map(Text::into_string);
            Ok(Planned::Network(Drawn::of(state, record, sight, near)))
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
            let LinksGetCard { id } = tisty_plugin::calls::read(args)?;
            let id = id.into_string();
            if let Some(tag) = id.strip_prefix('#')
                && !cards::tag_reached(state, record, tag)
            {
                return Err(Refused::Missing.into());
            }
            let mut sight = sight(state, record).in_the_brain(docs, state);
            let asked = id.parse().ok().and_then(|id| state.tasks.get(&id));
            if asked.is_some_and(|task| task_within(record, task)) {
                sight.shown.insert(id.clone());
            }
            if !sight.shows(&id) {
                return Err(Refused::Missing.into());
            }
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
        Method::LinkedPropose => Ok(linked_change(args, proposed::asked)?),
        Method::LinkedResolve => Ok(linked_change(args, proposed::resolving)?),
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
            let asked = crate::plugin_own::asked(method, args)?;
            Ok(Planned::Own(record.id.clone(), asked))
        }
        Method::SettingsGet => {
            crate::plugin_settings::asked(record)?;
            tisty_plugin::calls::read::<SettingsGet>(args)?;
            Ok(Planned::Settings(
                Box::new(record.clone()),
                crate::plugin_settings::Named::of(state, record),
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

/// What `every` asks of each task, with the status it may say put where the rest of the call looks for it.
#[cfg(tisty_flag = "plugin_api_next")]
fn narrowed(asked: &mut TasksList) -> Result<crate::plugin_next::selected_tasks::Wanted, Fault> {
    let Some(every) = asked.every.0.take() else {
        return Ok(crate::plugin_next::selected_tasks::Wanted::default());
    };
    let every = *every;
    if every.status.0.is_some() {
        if asked.status.0.is_some() {
            return Err(Fault::invalid("status"));
        }
        asked.status = every.status;
    }
    crate::plugin_next::selected_tasks::Wanted::of(every, "every")
}

// The index is read in one query that cannot be broken off; a stop only cuts the walk over what it found.
fn drawn(
    asked: Drawn,
    brain: Option<&Paths>,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Refused> {
    let Drawn {
        sight,
        near,
        dates,
        #[cfg(tisty_flag = "plugin_api_next")]
        groups,
    } = asked;
    let network =
        brain.and_then(|paths| brainsty::network(paths, |id| !stopped() && sight.shows(id), &near));
    let network = network.and_then(|mut network| {
        network.dated(&dates);
        links::network(network)
    });
    #[cfg(tisty_flag = "plugin_api_next")]
    let network = network.map(|one| network::grouped(one, groups));
    json(&network)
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
        Planned::Task(mut read, page) => {
            read.page = page.and_then(|file| read_whole(docs, &file, words).ok().map(cut));
            json(&read)
        }
        Planned::Doc(card, file, from, marks) => {
            let whole = read_whole(docs, &file, words)?;
            let (body, next) = cut_from(&whole, from);
            let on = match marks.is_empty() {
                true => Vec::new(),
                false => brainstorm::ideas_on(&whole),
            };
            let still = |one: &MarkedIdea| {
                on.iter()
                    .any(|idea| idea.heading == one.heading && idea.text == one.text)
            };
            json(&DocRead {
                card,
                print: (from == 0 && !body.cut).then(|| print_of_text(&whole)),
                body,
                next,
                ideas_flagged: marks.into_iter().filter(still).collect(),
                #[cfg(tisty_flag = "plugin_api_next")]
                fields: fields::of(&whole),
                #[cfg(tisty_flag = "plugin_api_next")]
                words_fields: fields::in_the_words(&whole),
            })
        }
        Planned::Entries(asked) => return entries::found(&asked, docs, words),
        Planned::Draw(asked) => return draw::found(&asked, docs, words, stopped),
        Planned::Search(asked) => search::found(&asked, docs, stopped),
        Planned::Blocks(asked) => {
            let drawer = words.and_then(Words::drawer);
            let paths = brain.ok_or(Refused::Failed)?;
            blocks::found(*asked, paths, drawer.as_deref(), stopped)
        }
        Planned::Network(asked) => drawn(asked, brain, stopped),
        Planned::Card(sight, id) => {
            let today = jiff::ZonedDateTime::now().date();
            let card = brain.and_then(|paths| {
                brainsty::card_of(paths, &id, today, |one| !stopped() && sight.shows(one))
            });
            json(&card.and_then(links::card))
        }
        // Its file is read and written only here, after the state's snapshot was let go.
        Planned::Own(id, asked) => {
            let paths = brain.ok_or(Refused::Failed)?;
            crate::plugin_own::answered(&paths.private(), &id, asked)
        }
        Planned::Settings(record, named) => {
            let paths = brain.ok_or(Refused::Failed)?;
            let manifest = crate::plugin_open::approved_manifest(&paths.plugins(), &record)
                .ok_or(Refused::Failed)?;
            json(&crate::plugin_settings::held_for(
                &paths.private(),
                &record.id,
                &manifest.contributes.settings,
                &named,
            ))
        }
        Planned::Sessions(asked) => {
            let paths = brain.ok_or(Refused::Failed)?;
            let now = jiff::Timestamp::now();
            let standing = standing_here(paths, &asked.task(), now);
            json(&crate::plugin_sessions::told(asked, standing))
        }
        Planned::Distros => json(&crate::plugin_bridge_platform::distros()),
        Planned::LinkedList(approved) => {
            let doors = Doors::here(&brain.ok_or(Refused::Failed)?.private());
            json(&linked::with_bases_here(|bases| {
                linked::listed(&approved, bases, &doors, stopped)
            })?)
        }
        Planned::LinkedGet(approved, path) => {
            let doors = Doors::here(&brain.ok_or(Refused::Failed)?.private());
            json(&linked::with_bases_here(|bases| {
                linked::read(&approved, &path, bases, &doors)
            })?)
        }
        // The window alone gets this answer: it shows the places to the person and tells the plugin only the names.
        Planned::LinkedAsk(record, patterns) => {
            let paths = brain.ok_or(Refused::Failed)?;
            let manifest = crate::plugin_open::approved_manifest(&paths.plugins(), &record)
                .ok_or(Refused::Failed)?;
            json(&linked::with_bases_here(|bases| {
                asked::targets(
                    &manifest.linked,
                    &record.linked,
                    patterns.as_deref(),
                    bases,
                    &Doors::here(&paths.private()),
                )
            })?)
        }
        // The window alone gets this too: the plugin learns how it ended, never what the file held.
        Planned::LinkedPropose(asked) => {
            json(&proposed::look(words.ok_or(Refused::Failed)?, asked)?)
        }
        Planned::Process(asked) => {
            let record = words.ok_or(Refused::Failed)?.record();
            #[cfg(tisty_flag = "plugin_api_next")]
            let asked = {
                let paths = brain.ok_or(Refused::Failed)?;
                crate::plugin_next::running::placed(asked, record, &paths.private())?
            };
            json(&process::look(record, asked)?)
        }
        Planned::LinkedTogether(all) => {
            let words = words.ok_or(Refused::Failed)?;
            let files = proposed::look_together(words, all, stopped)?;
            json(&serde_json::json!({ "kind": "together", "files": files }))
        }
        Planned::LinkedCheck(id, approved, path) => {
            let paths = brain.ok_or(Refused::Failed)?;
            let folder = led::folder(&paths.private(), &id);
            let here = tisty_core::machine::here().unwrap_or_default();
            let book = led::Book::open(&folder, &here);
            let want = |doc: &str, at: &Path| words?.wanted(doc, at).ok();
            let asked = led::Asked {
                approved: &approved,
                said: path.as_deref(),
                want: &want,
                doors: &Doors::here(&paths.private()),
            };
            let items = linked::with_bases_here(|bases| {
                led::status(&folder, &book, &asked, bases, stopped)
            })?;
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

// How this computer syncs and when it last did: never where, with whom or under which account.
pub fn sync_state(session: &Session, record: &Installed) -> Result<SyncState, Refused> {
    admitted(record, Method::SyncCheck)?;
    // Asked without a way to reach the cloud, so no carrier is built and no key is read with the session held.
    let chosen = tisty_carrier::chosen_with(session.config.sync.as_ref(), None).chosen;
    let mode = match chosen {
        tisty_carrier::Chosen::Folder => SyncMode::Folder,
        tisty_carrier::Chosen::Cloud => SyncMode::Cloud,
        tisty_carrier::Chosen::Alone | tisty_carrier::Chosen::Later => SyncMode::Off,
    };
    let last = session.config.synced_at.filter(|_| mode != SyncMode::Off);
    Ok(SyncState {
        mode,
        last_at: last.map(|at| at.to_string()),
    })
}

pub(crate) fn caught_up(session: &Mutex<Session>) -> Result<(), Fault> {
    crate::session::caught_up(session).map_err(why::unread)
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
        let said = sync_state(&held(session), record)?;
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
        return network::answered(session, record, args, stopped);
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
        let DocsListFolders {} = tisty_plugin::calls::read(args)?;
        let given = crate::plugin_folders::Given::read(&state, &paths.private(), &paths.plugins());
        let me = held(session).store.device().clone();
        let said = cards::folders_given(&state, record, &given, &me);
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
    if let Some(lacks) = lacks::nowhere(method).or_else(|| lacks::person(&record, method)) {
        return Err(Refused::Lacks(lacks).into());
    }
    let until = calls::patience(method);
    let (app, calls) = (window.app_handle(), window.state::<Calls>());
    let (record, asked) = (Arc::new(record), Arc::new((args, hand, page)));
    calls::until_free(&calls, (&id, &call), until, |ticket| {
        let (app, label) = (app.clone(), window.label().to_owned());
        let (record, asked) = (Arc::clone(&record), Arc::clone(&asked));
        // Off the async runtime: a plugin keeping its calls busy never holds a thread the window needs.
        let work = tauri::async_runtime::spawn_blocking(move || {
            let (args, hand, page) = &*asked;
            crate::UNFINISHED.of_window(&label, || {
                answered(
                    &app,
                    &label,
                    &record,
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
    record: &Installed,
    (method, args, hand): (Method, &Value, Option<&HandAt>),
    _page: Option<&str>,
    ticket: &Ticket,
) -> Result<Value, Fault> {
    use tauri::Manager;
    let session = app.state::<Mutex<Session>>();
    let approved = app.state::<Approved>();
    // Taken back while it runs, a permission ends the call it let in.
    let stopped = || ticket.stopped() || !approved.stands(record, method);
    let ended = |fault: Fault| match fault.why {
        Refused::Cancelled if !ticket.stopped() => {
            lacks::taken_back(approved.record(&record.id).as_ref(), method).into()
        }
        _ => why::told_out(fault),
    };
    #[cfg(tisty_flag = "plugin_api_next")]
    if let Method::Next(door) = method {
        plugin_letting::next_allowed(&session, record, door.name).map_err(ended)?;
        let asked = crate::plugin_next::Asked {
            app,
            label,
            record,
            door,
            args,
            page: _page,
            hand,
            pressed: hand.is_some(),
            stopped: &stopped,
            asking: &|now| ticket.waits_on_the_person(now),
        };
        return crate::plugin_next::answered(&asked).map_err(ended);
    }
    let apart = plugin_letting::asked_apart(&session, record, method);
    let apart = apart.map_err(|why| ended(why.into()))?;
    if method == Method::NetworkFetch {
        return net::call(app, label, record, args, &stopped).map_err(ended);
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
        let written = crate::plugin_docs::call(&session, record, method, args, &hand, &stopped)
            .map_err(ended)?;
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
            lacks::standing(&record, method, path.as_deref(), &doors, bases)
        })?;
        Ok::<_, Refused>(said.or_else(|| match method {
            Method::LinksGetPreview => files::shared_shut(&private, shared.as_deref()),
            _ if notices::answers(method) => notices::lacking_now(&app),
            _ => plugin_letting::lacking(&private, &record, method),
        }))
    });
    Ok(said.await.map_err(|_| Refused::Failed)??)
}

pub fn folders_of(session: &Session) -> (PathBuf, Option<PathBuf>) {
    (session.paths.private(), session.shared_now())
}

pub fn knocked(private: &Path, patterns: &[String]) {
    linked::with_bases_here(|bases| {
        let places = tisty_plugin::targets::starts(patterns, bases);
        Doors::here(private).knock(bases.home, places.into_iter().map(|(_, at)| at));
    });
}

pub fn folders_kept(
    (private, shared): (&Path, Option<&Path>),
    record: &Installed,
    method: Option<&str>,
    path: Option<&str>,
) -> Result<Vec<FolderKept>, Refused> {
    if method.and_then(Method::named) == Some(Method::LinksGetPreview) {
        let shut = files::shared_shut(private, shared).zip(shared);
        return Ok(shut
            .map(|(lacks, at)| FolderKept {
                folder: at.to_string_lossy().into_owned(),
                ask: Some(lacks.ask),
            })
            .into_iter()
            .collect());
    }
    linked::with_bases_here(|bases| {
        let names = lacks::named(record, path, bases)?;
        Ok(lacks::kept(&names, &Doors::here(private), bases))
    })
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
    let names = linked::with_bases_here(|bases| lacks::named(&record, path.as_deref(), bases))?;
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
