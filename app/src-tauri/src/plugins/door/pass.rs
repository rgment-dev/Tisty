use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use std::path::Path;
use tauri::AppHandle;
use tisty_core::api::documents::policy;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::event::Whose;
use tisty_core::model::{FolderId, Kept, ListId, TaskId};
use tisty_core::{State, Task};
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::accounts::{self, SIGN_IN, Service};
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::bridge::holds_whole;
use tisty_plugin::bridge::{LOCKED, Method, PRIVATE, Target, holds, holds_root, reaches, unlocks};
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::calls::Fault;
use tisty_plugin::calls::Refused;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::calls::store::SYNCED;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::family::Exit;
use tisty_plugin::keeping::Chosen;
use tisty_plugin::manifest::Root;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::own::PERMISSION;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::programs_here;
use tisty_plugin::record::{Grant, Installed};
use tisty_plugin::share;
use tisty_plugin::sheets::may_show;
#[cfg(tisty_flag = "plugin_api_next")]
use url::Url;

#[cfg(tisty_flag = "plugin_api_next")]
use super::blocks::may_change;
#[cfg(tisty_flag = "plugin_api_next")]
use super::folders::folder_known;
use super::folders::folder_reached;
#[cfg(tisty_flag = "plugin_api_next")]
use super::hidden::hidden;
use super::lacks;
use super::reach::{Place, put_away};
use super::sight::{sight, sight_of};
use crate::Session;
use crate::plugin_sheets::Sheets;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::asking::letting;
use crate::plugins::asking::letting::{CONFIRMED, Letting};
use crate::plugins::kept::approved::{Approved, Package};
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::blocks::BlockWritten;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::carried::name_of;
use crate::plugins::kept::found::{doc_named, list_of};
use crate::plugins::kept::prints::Prints;
use crate::plugins::kept::sight::Sight;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::stored::Store;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::synced::whose;
use crate::plugins::kept::talked::converses;
use crate::plugins::kept::who::{Who, who};
#[cfg(tisty_flag = "plugin_api_next")]
use crate::{Answer, Refusal, viewing::Fenced};

const READ: &str = "docs.read";
const SEES: &[&str] = &["tasks.read", READ, PRIVATE, LOCKED];

/// One call let in, and what it asked of what the person granted. Only the door makes one.
pub(crate) struct Pass {
    record: Installed,
    method: Method,
    used: Mutex<Vec<Question>>,
    whole: AtomicBool,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Question {
    Holds(String),
    Doc(String, Place),
    /// That permission over all there is, held to no folder.
    #[cfg(tisty_flag = "plugin_api_next")]
    Whole(String),
    /// That permission over a folder of Tisty's own.
    Root(String, Root),
    #[cfg(tisty_flag = "plugin_api_next")]
    Program(String),
    /// The tasks of a list, or those in none.
    Tasks(String, Option<String>),
    Site(String),
    Linked(String),
    Sheet(String),
    /// What it was granted to see of the person's tasks and documents, for who looks at all of them at once.
    Sight(Vec<Grant>),
    #[cfg(tisty_flag = "plugin_api_next")]
    Service(Box<Service>),
}

impl Question {
    pub(super) fn is_yes(&self, record: &Installed) -> bool {
        match self {
            Self::Holds(permission) => holds(record, permission),
            Self::Doc(permission, place) => place.is_reached(record, permission),
            #[cfg(tisty_flag = "plugin_api_next")]
            Self::Whole(permission) => holds_whole(record, permission),
            Self::Root(permission, root) => holds_root(record, permission, *root),
            #[cfg(tisty_flag = "plugin_api_next")]
            Self::Program(name) => programs_here::given(record).contains(name.as_str()),
            Self::Tasks(permission, list) => {
                let list = list.as_deref();
                reaches(record, permission, Target::Task { list })
            }
            Self::Sheet(kind) => may_show(record, kind),
            Self::Linked(pattern) => record.linked.contains(pattern),
            Self::Sight(all) => all.iter().all(|one| seeing(record).any(|now| now == one)),
            Self::Site(host) => share::hosts(record).contains(host),
            #[cfg(tisty_flag = "plugin_api_next")]
            Self::Service(service) => accounts::given(record).contains(service),
        }
    }
}

pub(crate) fn let_in(record: Installed, method: Method) -> Result<Pass, Refused> {
    match lacks::nowhere(method).or_else(|| lacks::person(&record, method)) {
        Some(lacks) => Err(Refused::Lacks(lacks)),
        None => Ok(Pass {
            record,
            method,
            used: Mutex::default(),
            whole: AtomicBool::new(false),
        }),
    }
}

/// What it reaches of the person's documents.
impl Pass {
    pub(crate) fn reads(&self, state: &State, kept: &Kept) -> bool {
        self.doc_within(state, kept, READ)
    }

    /// Whether it reads the page of that task, which it does only with the task.
    pub(crate) fn reads_page(&self, state: &State, kept: &Kept, task: TaskId) -> bool {
        let shut = state.shut(kept.id);
        let task = state.tasks.get(&task);
        let place = || Place::of(state, &self.record, kept, READ, shut);
        task.is_some_and(|task| self.reads_task(task))
            && self.asks(Question::Doc(READ.to_owned(), place()))
    }

    /// Whether what it was granted lets it know of that folder, though it may not reach it.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub(crate) fn knows_folder(&self, state: &State, permission: &str, id: FolderId) -> bool {
        self.looks();
        folder_known(state, &self.record, permission, id)
    }

    /// Whether it reaches what is in those folders of AGENTS.
    pub(crate) fn in_agents(&self, folders: Vec<String>, permission: &str) -> bool {
        self.asks(Question::Doc(
            permission.to_owned(),
            Place::in_agents(folders),
        ))
    }

    /// The same, whether or not the document is put away.
    fn within(&self, state: &State, kept: &Kept, permission: &str) -> bool {
        let place = Place::of(state, &self.record, kept, permission, false);
        self.asks(Question::Doc(permission.to_owned(), place))
    }

    /// Whether that permission reaches every document of a type, or the type while there is none.
    pub(crate) fn reaches_type(&self, state: &State, class: &str, permission: &str) -> bool {
        let of_class =
            |kept: &&Kept| kept.page_of.is_none() && policy::class_unread(state, kept) == class;
        let mut there = state.papers().filter(of_class).peekable();
        match there.peek() {
            Some(_) => there.all(|kept| self.within(state, kept, permission)),
            None => self.asks(Question::Doc(
                permission.to_owned(),
                Place::of_type(state, class),
            )),
        }
    }

    /// Whether that permission reaches what would be new in that folder, though it is put away.
    pub(crate) fn reaches_into(
        &self,
        state: &State,
        folder: Option<FolderId>,
        permission: &str,
    ) -> bool {
        let place = Place::into(state, folder, false);
        self.asks(Question::Doc(permission.to_owned(), place))
    }

    /// The same by what was given over any folder: leave over that of assistants alone says nothing here.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub(crate) fn reaches_as_any(
        &self,
        state: &State,
        folder: Option<FolderId>,
        permission: &str,
    ) -> bool {
        let place = Place::into(state, folder, false).of_any();
        self.asks(Question::Doc(permission.to_owned(), place))
    }

    /// Whether standing there would put a document within a permission that does not reach it where it stands: no plugin
    /// gives itself what the person kept from it.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub(crate) fn gains(&self, state: &State, is: &Kept, then: &Kept) -> bool {
        let reached = |kept: &Kept, permission: &str| self.doc_within(state, kept, permission);
        let mut all = self.record.granted.iter();
        all.any(|one| reached(then, &one.id) && !reached(is, &one.id))
    }

    pub(crate) fn holds_root(&self, permission: &str, root: Root) -> bool {
        self.asks(Question::Root(permission.to_owned(), root))
    }

    /// What it knows that document by, and each of its entries.
    pub(crate) fn prints(&self, now: &Session, doc: &str) -> Prints<'_> {
        let reads = doc_named(&now.state, doc).is_some_and(|kept| self.reads(&now.state, kept));
        Prints::of(now, self.id(), doc, reads)
    }

    pub(crate) fn doc_within(&self, state: &State, kept: &Kept, permission: &str) -> bool {
        // To tell a document is put away may walk every task, so one that may see those leans on that instead.
        let unlocked = unlocks(&self.record);
        let held_back = !unlocked && put_away(state, kept);
        let place = Place::of(state, &self.record, kept, permission, held_back);
        let reached = self.asks(Question::Doc(permission.to_owned(), place));
        reached && (!unlocked || self.asks(Question::Holds(LOCKED.to_owned())))
    }
}

fn seeing(record: &Installed) -> impl Iterator<Item = &Grant> {
    let all = record.granted.iter();
    all.filter(|one| SEES.contains(&one.id.as_str()) && record.within_ceiling(one))
}

/// What it sees of all the person has.
impl Pass {
    pub(crate) fn sees_folder(&self, state: &State, id: FolderId) -> bool {
        self.looks();
        folder_reached(state, &self.record, id)
    }

    /// Every task and document it sees, and whether it may be told of a tag or a file beside one.
    pub(crate) fn sight(&self, state: &State, docs: &Path) -> Sight {
        self.looks();
        sight(state, &self.record).in_the_brain(docs, state)
    }

    /// The same for one it asks for by its id, or nothing when that one is not in sight.
    pub(crate) fn sight_of(&self, state: &State, docs: &Path, id: &str) -> Option<Sight> {
        self.looks();
        sight_of(state, docs, &self.record, id)
    }

    fn looks(&self) {
        self.asks(Question::Sight(seeing(&self.record).cloned().collect()));
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
impl Pass {
    /// Whether it sees a task or a document, or may be told of a tag or a file beside one.
    pub(crate) fn sees(&self, state: &State, docs: &Path) -> impl Fn(&str) -> bool + use<> {
        let sight = self.sight(state, docs);
        move |id| sight.shows(id)
    }

    /// Whether that permission reaches a document it may be told of: one its reading is kept out of is not there for it.
    pub(crate) fn reaches_doc(&self, state: &State, kept: &Kept, permission: &str) -> bool {
        self.doc_within(state, kept, permission) && (!self.holds(READ) || self.reads(state, kept))
    }

    /// Whether that permission reaches what is made in that folder, or in none.
    pub(crate) fn makes_in(
        &self,
        state: &State,
        folder: Option<FolderId>,
        permission: &str,
    ) -> bool {
        if folder.is_some_and(|at| !state.folders.contains_key(&at)) {
            return false;
        }
        let away = folder.is_some_and(|at| state.folder_away(at));
        let unlocked = away && unlocks(&self.record);
        let place = Place::into(state, folder, away && !unlocked);
        self.asks(Question::Doc(permission.to_owned(), place))
            && (!unlocked || self.asks(Question::Holds(LOCKED.to_owned())))
    }

    /// Whether that permission reaches a document where it was in the past, though it was put away then.
    pub(crate) fn reached_then(&self, then: &State, was: &Kept, permission: &str) -> bool {
        self.within(then, was, permission)
    }

    pub(crate) fn holds_whole(&self, permission: &str) -> bool {
        self.asks(Question::Whole(permission.to_owned()))
    }

    /// Whether it may change by itself a block of a document, drawn in that language.
    pub(crate) fn writes_block(&self, now: &Session, file: &str, language: &str) -> Answer<()> {
        if !(self.holds("ui.blocks") && self.holds("blocks.write")) {
            return Err(Refusal::of("blockDenied"));
        }
        let drawn = (now.config.plugins_mermaid.as_deref(), language);
        may_change(
            &now.paths.docs(),
            &now.state,
            file,
            &self.record,
            drawn,
            false,
        )
    }

    /// What it keeps for itself, in the parts it may use.
    pub(crate) fn store(&self) -> Store<'_> {
        self.holds(PERMISSION);
        self.holds(SYNCED);
        Store::of(&self.record)
    }

    /// Whether the person keeps that document from it, and not only out of its reach.
    pub(crate) fn kept_from(&self, state: &State, kept: &Kept) -> bool {
        self.looks();
        hidden(state, &self.record, kept)
    }
}

/// What the person lets it go out to, and how.
#[cfg(tisty_flag = "plugin_api_next")]
impl Pass {
    /// Every service it may sign in to now.
    pub(crate) fn services(&self) -> Vec<Service> {
        self.services_that(&|_| true)
    }

    /// The one signed in to at that address, or none when it never asked for it.
    pub(crate) fn service(&self, at: &Url) -> Result<Option<Service>, Refused> {
        let there = |one: &Service| one.sign_in_at == *at;
        match self.services_that(&there).into_iter().next() {
            None if accounts::declared(&self.record).iter().any(there) => Err(self.lacks(SIGN_IN)),
            service => Ok(service),
        }
    }

    fn services_that(&self, fits: &dyn Fn(&Service) -> bool) -> Vec<Service> {
        let mut all = accounts::given(&self.record);
        all.retain(|one| fits(one) && self.asks(Question::Service(Box::new(one.clone()))));
        all
    }

    /// Whether what it does may go out now, or why not.
    pub(crate) fn may_go(&self, session: &Mutex<Session>, exit: Exit) -> Result<(), Fault> {
        letting::next_allowed(session, &self.record, exit)?;
        if exit.goes_beyond() && letting::allowed_now(session, &self.record)? {
            self.holds(CONFIRMED);
        }
        Ok(())
    }

    /// The same call let in and out as its plugin is now, for a yes the person gives once it ended.
    pub(crate) fn anew(
        &self,
        approved: &Approved,
        session: &Mutex<Session>,
    ) -> Result<Self, Fault> {
        let now = approved.record(self.id()).ok_or(Refused::Stopped)?;
        if !self.stands(approved) {
            return Err(Refused::Stopped.into());
        }
        let pass = let_in(now, self.method)?;
        if let Method::Next(door) = self.method {
            pass.may_go(session, door.exit)?;
        }
        Ok(pass)
    }

    /// Whether it may ask if that program is on this computer.
    pub(crate) fn finds(&self, program: &str) -> bool {
        self.asks(Question::Program(program.to_owned()))
    }

    /// As it is called in the person's language.
    pub(crate) fn name(&self, app: &AppHandle, session: &Mutex<Session>) -> String {
        name_of(app, session, &self.record)
    }

    /// What the person is told once it wrote in that block.
    pub(crate) fn told(&self, fenced: &Fenced) -> Option<BlockWritten> {
        BlockWritten::told(&self.record, fenced)
    }

    /// As what it keeps in Tisty is signed.
    pub(crate) fn whose(&self) -> Whose {
        whose(&self.record)
    }
}

impl Pass {
    /// Whether it reaches that task by its id, though it is folded inside its twin.
    pub(crate) fn names_task(&self, task: &Task) -> bool {
        !task.put_away() && self.asks(Question::Tasks("tasks.read".to_owned(), list_of(task)))
    }

    /// The task of that id, when it reads it.
    pub(crate) fn reads_task(&self, task: &Task) -> bool {
        !task.folded() && self.names_task(task)
    }

    pub(crate) fn task_read<'a>(&self, state: &'a State, id: TaskId) -> Result<&'a Task, Refused> {
        self.needs("tasks.read")?;
        let task = state.tasks.get(&id).filter(|task| self.names_task(task));
        task.ok_or(Refused::Missing)
    }

    /// Whether that permission reaches the tasks of that list, or those in none.
    pub(crate) fn reaches_tasks(&self, permission: &str, list: Option<ListId>) -> bool {
        let list = list.map(|one| one.to_string());
        self.asks(Question::Tasks(permission.to_owned(), list))
    }

    /// The same plugin let in to another call, that ends by itself.
    pub(crate) fn also(&self, method: Method) -> Result<Self, Refused> {
        let_in(self.record.clone(), method)
    }

    /// Whether it draws that type because the person chose it.
    pub(crate) fn chosen_for(
        &self,
        (sheets, approved): (&Sheets, &Approved),
        chosen: &Chosen,
        kind: &str,
    ) -> bool {
        sheets.chose(approved, chosen, kind, &self.record)
    }

    /// The name its package gives it, in no language.
    pub(crate) fn package_name(&self) -> &str {
        &self.record.name
    }

    pub(crate) fn speaks_next(&self) -> bool {
        self.record.speaks_next()
    }

    pub(crate) fn id(&self) -> &str {
        &self.record.id
    }

    pub(crate) fn print(&self) -> &str {
        &self.record.print
    }

    /// As the person reads it.
    pub(crate) fn who(&self) -> Who {
        who(&self.record)
    }

    pub(crate) fn package(&self) -> Package {
        Package::of(&self.record)
    }

    /// Whether what it writes may be what an agent told it.
    pub(crate) fn converses(&self) -> bool {
        converses(&self.record)
    }

    pub(crate) fn holds(&self, permission: &str) -> bool {
        self.asks(Question::Holds(permission.to_owned()))
    }

    /// Whether the person let it show its page for documents of that kind.
    pub(crate) fn shows(&self, kind: &str) -> bool {
        self.asks(Question::Sheet(kind.to_owned()))
    }

    pub(crate) fn lacks(&self, permission: &'static str) -> Refused {
        lacks::of(&self.record, permission)
    }

    /// A yes to that permission, or what the plugin is told without it.
    pub(crate) fn needs(&self, permission: &'static str) -> Result<(), Refused> {
        match self.holds(permission) {
            true => Ok(()),
            false => Err(self.lacks(permission)),
        }
    }

    /// Every pattern of files outside Tisty it may reach now.
    pub(crate) fn linked(&self) -> Vec<String> {
        let mut all = self.record.linked.clone();
        all.retain(|one| self.asks(Question::Linked(one.clone())));
        all
    }

    /// Every site it may send to now.
    pub(crate) fn sites(&self) -> Vec<String> {
        let mut all = share::hosts(&self.record);
        all.retain(|one| self.asks(Question::Site(one.clone())));
        all
    }

    pub(crate) fn way_out<'a>(
        &'a self,
        app: &'a AppHandle,
        stopped: &'a dyn Fn() -> bool,
    ) -> Result<Letting<'a>, Refused> {
        let letting = Letting::of(app, &self.record, stopped)?;
        if letting.asks() {
            self.holds(CONFIRMED);
        }
        Ok(letting)
    }

    /// All that was granted, for who does not ask the pass yet: taking any of it back ends the call.
    pub(crate) fn whole(&self) -> &Installed {
        self.whole.store(true, Ordering::SeqCst);
        &self.record
    }

    /// For what is judged beside it in the door.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub(super) fn judged(&self) -> &Installed {
        &self.record
    }

    // Only a yes is leaned on: what was a no cannot be taken back.
    pub(super) fn asks(&self, question: Question) -> bool {
        let yes = question.is_yes(&self.record);
        let mut used = self.used();
        if yes && !used.contains(&question) {
            used.push(question);
        }
        yes
    }

    fn used(&self) -> MutexGuard<'_, Vec<Question>> {
        self.used.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the call may go on: its plugin open as it was, and a yes still said to all it asked.
    pub(crate) fn stands(&self, approved: &Approved) -> bool {
        if self.whole.load(Ordering::SeqCst) || !matches!(self.method, Method::Next(_)) {
            return approved.stands(&self.record, self.method)
                && approved.is_open_as(&self.record.id, |now| self.still_yes(now));
        }
        approved.is_open_as(&self.record.id, |now| {
            *now == self.record
                || (now.print == self.record.print
                    && lacks::person(now, self.method).is_none()
                    && self.still_yes(now))
        })
    }

    fn still_yes(&self, now: &Installed) -> bool {
        self.used().iter().all(|one| one.is_yes(now))
    }
}

#[cfg(test)]
#[path = "pass_testing.rs"]
pub mod testing;
#[cfg(all(test, tisty_flag = "plugin_api_next"))]
#[path = "pass_test.rs"]
mod tests;
