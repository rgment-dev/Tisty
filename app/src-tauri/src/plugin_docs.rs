use std::path::Path;
use std::sync::Mutex;

use serde_json::Value;
use tisty_core::State;
use tisty_core::api::documents::diary;
use tisty_core::api::documents::docs::{self, BODY_AT_MOST};
use tisty_core::api::documents::history;
use tisty_core::api::documents::kinds::{self, Mode, Rewrite};
use tisty_core::api::documents::places::Making;
use tisty_core::api::documents::policy::{self, Plugins};
use tisty_core::api::links::brainstorm;
use tisty_core::api::syncing::agents::{self, Card, Renamed};
use tisty_core::api::tasks::assistant_notes;
use tisty_core::api::tasks::herald::Happening;
use tisty_core::event::{Idea, Way, Whence};
use tisty_core::model::{Kept, TaskId};
use tisty_markdown::front;
use tisty_plugin::bridge::{Kind, Method, Seen, Target, holds_root, reaches};
use tisty_plugin::calls::docs::{
    DocWritten, DocsAddEntry, DocsAppend, DocsCreate, DocsMoveEntry, DocsUnflag, DocsUpdate,
    EntryGoes, EntryMoved,
};
use tisty_plugin::calls::{Fault, json, read};
use tisty_plugin::keeping::Chosen;
use tisty_plugin::manifest::Root;
use tisty_plugin::record::Installed;

use crate::answers::laying::held_alone;
use crate::answers::papers::{book_of, made_with, named_anew, unwritten, writable};
use crate::plugin_bridge::{Refused, admitted};
use crate::plugin_sheets::Sheets;
use crate::plugins::asking::agents::header::{heads_a_skill, name_stands};
use crate::plugins::door::pass::let_in;
use crate::plugins::door::prints::Prints;
use crate::plugins::door::reach::{doc_judged, doc_within, doc_writable};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::found::{doc_named, folders_up};
use crate::plugins::kept::kinds::{class_kept, own_kinds};
use crate::plugins::kept::linked_book::linked_to;
use crate::plugins::kept::talked::converses;
use crate::plugins::kept::why::{because, told, unread};
use crate::plugins::running::capture::Captures;
use crate::to_window::{ToWindow, wrote_beyond, wrote_in};
use crate::viewing::Stirred;
use crate::{Refusal, Session};

#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugin_docs_drafted.rs"]
pub mod drafted;
#[path = "plugin_docs_entries.rs"]
mod entries;
#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugin_docs_many.rs"]
pub mod many;
#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugin_docs_placed.rs"]
pub mod placed;

pub use entries::leaving;

pub const PERMISSION: &str = "docs.write";

/// Where the person did it, as the window saw it: the type of the sheet, and the document it had in view.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct HandAt {
    pub kind: String,
    #[serde(default)]
    pub doc: Option<String>,
}

/// What the person did right before a write, as the window saw it: it tells whose words they are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hand {
    /// The type of the sheet they pressed or typed in, once for each write.
    pub sheet: Option<String>,
    /// The document that sheet had in view: a press there says nothing of any other.
    pub doc: Option<String>,
    /// Whether the plugin is the one they chose for that type.
    pub chosen: bool,
    /// What they last wrote in the quick capture for this plugin.
    pub captured: Option<String>,
    /// Whether an agent might have told the plugin these words before it lost the permission to talk with one.
    pub talked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Whose {
    /// The person's own, through the plugin: nobody has to tell them, and the history says it came through it.
    Person,
    Plugin,
}

impl Hand {
    /// Whether these are the words of the capture, whatever blanks go around them.
    pub fn wrote(&self, said: &str) -> bool {
        self.captured.as_deref().map(str::trim) == Some(said.trim())
    }
}

impl Whose {
    fn told(self) -> bool {
        self == Self::Plugin
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Made {
    pub id: TaskId,
    pub title: String,
}

#[derive(Debug)]
pub struct Written {
    pub said: Value,
    pub doc: String,
    pub stirred: Vec<Stirred>,
    pub told: bool,
    pub task: Option<Made>,
}

#[cfg(tisty_flag = "plugin_api_next")]
impl Written {
    const fn nothing() -> Self {
        Self {
            said: Value::Null,
            doc: String::new(),
            stirred: Vec::new(),
            told: false,
            task: None,
        }
    }
}

pub fn answers(method: Method) -> bool {
    method.permission() == PERMISSION
}

pub fn call(
    session: &Mutex<Session>,
    record: &Installed,
    method: Method,
    args: &Value,
    hand: &Hand,
    stopped: &dyn Fn() -> bool,
) -> Result<Written, Fault> {
    admitted(record, method)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::kept::promised::taken(record.speaks_next(), method, args)?;
    caught_up(session)?;
    let said = Asked {
        #[cfg(tisty_flag = "plugin_api_next")]
        opens: placed::opens(session, record, method, args),
        ..Asked::of(session, record, hand, stopped)
    };
    #[cfg_attr(not(tisty_flag = "plugin_api_next"), expect(unused_mut))]
    let mut written = match method {
        Method::DocsUpdate => said.rewritten(&read(args)?),
        Method::DocsAppend => said.appended(&read(args)?),
        #[cfg(tisty_flag = "plugin_api_next")]
        Method::DocsAddEntry => said.added(&placed::entry_asked(record, args)?),
        #[cfg(not(tisty_flag = "plugin_api_next"))]
        Method::DocsAddEntry => said.added(&read(args)?),
        Method::DocsCreate => said.created(&read(args)?),
        Method::DocsUnflag => said.unflagged(read(args)?),
        Method::DocsMoveEntry => said.moved(&read(args)?),
        Method::DocsUpdateEntry => said.corrected(&read(args)?),
        Method::DocsDeleteEntry => said.deleted(&read(args)?),
        _ => Err(Refused::Unknown.into()),
    }?;
    #[cfg(tisty_flag = "plugin_api_next")]
    {
        // Only a try leaves nothing said, and whoever asked for it answers.
        if written.said.is_null() {
            return Ok(written);
        }
        if matches!(method, Method::DocsAppend | Method::DocsCreate) {
            written.said["things"] = Value::Array(Vec::new());
            written.said["answer"] = json(&tisty_plugin::calls::things::Outcome::Done)?;
            written.said["review"] = Value::Null;
        }
        written.said =
            crate::plugins::kept::promised::to(record.speaks_next(), method, written.said);
    }
    let _ = caught_up(session);
    Ok(written)
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Told {
    pub plugin: String,
    pub doc: String,
}

pub fn said(app: &tauri::AppHandle, record: &Installed, written: Written) -> Value {
    for stirred in written.stirred {
        wrote_in(app, stirred);
    }
    if let Some(Made { id, title }) = written.task {
        wrote_beyond(app);
        if written.told {
            let told = crate::plugins::asking::tasks::Told {
                plugin: record.id.clone(),
                task: id.to_string(),
            };
            let _ = ToWindow::PluginTask(told).to(app, "main");
        } else {
            let _ = crate::herald::told(app, Happening::Filed { title });
        }
        return written.said;
    }
    if written.told {
        let told = Told {
            plugin: record.id.clone(),
            doc: written.doc,
        };
        let _ = ToWindow::PluginDoc(told).to(app, "main");
    }
    written.said
}

pub fn handed(app: &tauri::AppHandle, record: &Installed, at: Option<&HandAt>) -> Hand {
    use tauri::Manager;
    let chosen = at.is_some_and(|at| {
        let private = crate::held(&app.state::<Mutex<Session>>()).paths.private();
        let (sheets, approved) = (app.state::<Sheets>(), app.state::<Approved>());
        sheets.chose(&approved, &Chosen::read(&private), &at.kind, record)
    });
    Hand {
        sheet: at.map(|at| at.kind.clone()),
        doc: at.and_then(|at| at.doc.clone()),
        chosen,
        captured: app.state::<Captures>().last(&record.id),
        talked: false,
    }
}

/// The person said yes to the entry they were shown: it is judged again, and one that moved refuses.
#[tauri::command]
pub async fn plugin_entry_yes(
    window: tauri::WebviewWindow,
    approved: tauri::State<'_, Approved>,
    id: String,
    args: Value,
    hand: HandAt,
) -> crate::Answer<Value> {
    use tauri::Manager;
    crate::plugins::kept::from_window::only(&window, "main")?;
    let app = window.app_handle().clone();
    let record = approved
        .record(&id)
        .ok_or_else(|| crate::Refusal::of("gone"))?;
    crate::elsewhere(move || {
        let _asked = crate::UNFINISHED.after();
        let session = app.state::<Mutex<Session>>();
        let hand = handed(&app, &record, Some(&hand));
        let method = Method::DocsDeleteEntry;
        call(&session, &record, method, &args, &hand, &|| false)
            .map(|written| said(&app, &record, written))
    })
    .await?
    .map_err(|fault| crate::Refusal::of(crate::plugin_bridge::undone(fault.why)))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ideas {
    AsTheyAre,
    Arriving,
    /// One entry changes in its place, which a document that is only added to takes from the person's hand.
    InPlace,
}

/// How a document is open to a plugin that would change it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Opened {
    AsAny,
    /// Written for an assistant, by one the person let into the folder of assistants.
    ForAgents,
    /// The same, when the person is to be shown what changes and where it goes before anything is written.
    #[cfg(tisty_flag = "plugin_api_next")]
    Shown,
}

/// Whether a plugin may change what this document says at all, whatever it would say. One written for an assistant opens
/// only with `through`, a permission given over that very folder; given over all or over another, it stays shut.
pub(crate) fn open_to_change(
    now: &Session,
    through: Option<(&Installed, &str)>,
    kept: &Kept,
) -> Result<Opened, Fault> {
    let lets = || through.is_some_and(|(record, one)| holds_root(record, one, Root::Agents));
    opens_to_change(now, &lets, kept)
}

/// The same, for who asks by itself whether the folder of assistants is open to it.
pub(crate) fn opens_to_change(
    now: &Session,
    lets: &dyn Fn() -> bool,
    kept: &Kept,
) -> Result<Opened, Fault> {
    let opened = match agents::owns(&now.paths.docs(), &now.state, kept) {
        false => Opened::AsAny,
        true if lets() => Opened::ForAgents,
        true => {
            return Err(because(
                Refused::Unfit,
                Refusal::of("agentDocNotForPlugins"),
            ));
        }
    };
    // Only what the plugin looks after outside by itself; what Tisty keeps the same as a file follows on its own.
    if linked_to(&now.paths, &kept.file) {
        return Err(Refused::Unfit.into());
    }
    if kept.compacted.is_some() {
        return Err(because(Refused::Unfit, Refusal::of("compactionUnjudged")));
    }
    writable(&now.state, &kept.file).map_err(refused)?;
    Ok(opened)
}

/// What a document is changes only by the person's own hand, and so does what an assistant takes it for.
pub(crate) fn stays_as_it_is(
    opened: Opened,
    class: &str,
    (was, will): (&str, &str),
    ideas: Ideas,
) -> Result<(), Fault> {
    let declared = kinds::declared(class);
    if ideas != Ideas::InPlace && declared.is_some_and(|one| one.write.rewrite == Rewrite::No) {
        return Err(Refused::Unfit.into());
    }
    let as_notes = front::noted(was) && front::noted(will);
    let holds_ideas = declared.is_some() || as_notes || ideas == Ideas::Arriving;
    let claimed = [was, will].map(agents::claimed);
    let as_told = match opened {
        Opened::AsAny => claimed == [false, false],
        Opened::ForAgents => {
            claimed[0] == claimed[1] && taken_alike(was, will) && may_be_called(was, will)
        }
        #[cfg(tisty_flag = "plugin_api_next")]
        Opened::Shown => claimed[0] == claimed[1] && goes_elsewhere(was, will),
    };
    match as_told && class_kept(was, will, holds_ideas) {
        true => Ok(()),
        false => Err(Refused::Unfit.into()),
    }
}

/// Whether an assistant takes both for the same: the kind, the place, how it is written and when it runs. One whose header
/// gives no card may be a value away from giving another, so then the headers are one.
fn taken_alike(was: &str, will: &str) -> bool {
    let header = |body: &str| front::span(body).map(|at| body[at].to_owned());
    match (Card::of(was), Card::of(will)) {
        (None, None) => header(was) == header(will),
        (was, will) => was == will,
    }
}

/// Whether a skill keeps its name, or takes one a skill may have and Tisty does not.
fn may_be_called(was: &str, will: &str) -> bool {
    let Some(card) = Card::of(will).filter(heads_a_skill) else {
        return true;
    };
    match agents::renamed(was, will) {
        Renamed::No => true,
        Renamed::To(name) => name_stands(&card, &name),
        Renamed::Unsure => false,
    }
}

/// Whether all an assistant takes otherwise is where a rule or a skill goes. What runs, and what it remembers, stays put.
#[cfg(tisty_flag = "plugin_api_next")]
fn goes_elsewhere(was: &str, will: &str) -> bool {
    use tisty_core::api::syncing::agents::Kind::{Rule, Skill};
    let moves = |card: &Card| matches!(card.kind, Rule | Skill);
    let cards = Card::of(was).zip(Card::of(will));
    taken_alike(was, will)
        || cards
            .is_some_and(|(was, will)| moves(&was) && moves(&will) && was.computer == will.computer)
}

/// What an assistant is told a document is and when to read it, in whichever of its headers.
fn told_of_it(body: &str) -> Vec<(String, Vec<String>)> {
    let inner = front::inner(body).map_or("", |at| &body[at..]);
    let all = front::fields(body).into_iter().chain(front::fields(inner));
    all.filter(|one| told_to_agents(&one.key))
        .map(|one| (one.key.to_ascii_lowercase(), one.values))
        .collect()
}

/// Why a plugin is refused what the person is to be shown first. Its page never hears this code: Tisty's window asks them.
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) const SHOWN_FIRST: &str = "agentDocShownFirst";

#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn shown_first() -> Fault {
    because(Refused::Unfit, Refusal::of(SHOWN_FIRST))
}

/// The person says yes to these, whoever writes them.
pub(crate) fn told_to_agents(name: &str) -> bool {
    [front::AGENT, "name", "description"]
        .iter()
        .any(|one| name.eq_ignore_ascii_case(one))
}

/// What the history does with what the document said before.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Keeps {
    AsAlways,
    /// The person was told it stays there, so a second one right after never takes the place of the first.
    EveryOne,
}

struct Change {
    file: String,
    was: String,
    will: String,
    class: &'static str,
}

struct Asked<'a> {
    session: &'a Mutex<Session>,
    record: &'a Installed,
    /// The permission whose reach these documents are judged by.
    opens: &'static str,
    hand: &'a Hand,
    stopped: &'a dyn Fn() -> bool,
    /// Told what a new entry goes to and what it says, right before it is written.
    about: Option<&'a About<'a>>,
}

type About<'a> = dyn Fn(&str, &str) -> Result<(), Fault> + 'a;

/// How a document is judged before it changes: by whom, through which permission, and whether the person is shown it first.
struct Judging<'a> {
    record: &'a Installed,
    opens: &'static str,
    stopped: &'a dyn Fn() -> bool,
    #[cfg(tisty_flag = "plugin_api_next")]
    shown: bool,
}

impl Judging<'_> {
    /// What opens the folder of assistants. The leave to write anywhere never did, and one plugin or another has it already.
    fn through(&self) -> Option<(&Installed, &str)> {
        (self.opens != PERMISSION).then_some((self.record, self.opens))
    }

    fn judged(
        &self,
        now: &Session,
        id: &str,
        ideas: Ideas,
        make: impl FnOnce(&str) -> Result<String, Fault>,
    ) -> Result<Change, Fault> {
        let root = now.paths.docs();
        let kept = doc_named(&now.state, id)
            .filter(|kept| doc_within(&now.state, self.record, kept, self.opens))
            .ok_or(Refused::Missing)?;
        let opened = open_to_change(now, self.through(), kept)?;
        #[cfg(tisty_flag = "plugin_api_next")]
        let opened = match (opened, self.shown) {
            (Opened::ForAgents, true) => Opened::Shown,
            (opened, _) => opened,
        };
        // Those of another computer are only read here, by a plugin as by the person.
        crate::answers::agents_homes::read_here(now, &kept.file)
            .map_err(|why| because(Refused::Unfit, why))?;
        let class = policy::class_held(&root, &now.state, kept);
        let file = kept.file.clone();
        let was = docs::read(&root, &file).map_err(unread)?;
        let will = docs::settled(&make(&was)?);
        if will.len() as u64 > BODY_AT_MOST {
            return Err(Refused::TooBig.into());
        }
        stays_as_it_is(opened, class, (&was, &will), ideas)?;
        if opened == Opened::ForAgents && told_of_it(&was) != told_of_it(&will) {
            return Err(Refused::Unfit.into());
        }
        let declared = kinds::declared(class);
        let most = declared.and_then(|one| Some(one.entries.as_ref()?.at_most));
        if most.is_some_and(|most| longer(&was, &will, most)) {
            return Err(Fault::invalid("text"));
        }
        if (self.stopped)() {
            return Err(Refused::Cancelled.into());
        }
        Ok(Change {
            file,
            was,
            will,
            class,
        })
    }
}

/// Whose hand writes, and whether an agent may have told it the words.
struct By<'a> {
    record: &'a Installed,
    talks: bool,
}

impl By<'_> {
    // What it said before is kept first, as before this plugin, whoever's the words are.
    fn rewrite(
        &self,
        now: &mut Session,
        alone: &docs::Alone,
        change: Change,
        whose: Whose,
        keeps: Keeps,
    ) -> Result<Written, Fault> {
        let Change {
            file, was, will, ..
        } = change;
        let print = docs::print_of_text(&was);
        let through = tisty_core::api::mcp::agent::through_plugin(&self.record.id);
        let by = history::Writer::now(now.paths.data(), Some(through));
        let by = match keeps {
            Keeps::AsAlways => by,
            Keeps::EveryOne => by.always(),
        };
        let made = docs::rewrite(alone, &by, &file, &will, &print)
            .map_err(|why| self.fault_of(now, &file, refused(unwritten(why))))?;
        let docs::Rewrite::Made { whole, .. } = made else {
            return Err(self.fault_of(now, &file, Refused::Changed.into()));
        };
        let hand = match whose {
            Whose::Plugin => None,
            Whose::Person => crate::signing(&now.state),
        };
        self.signing(now, whose, |now| {
            now.corpus.forget(&file);
            let title = docs::titled(&whole);
            let book = book_of(now, &file, &title);
            now.retell(&file, &whole, hand);
            named_anew(now, alone, book, &file, &title);
        });
        self.written(now, &file, (&was, &whole), whose.told())
    }

    /// What it is told of a document that says `whole` by now, where it said `was`.
    fn written(
        &self,
        now: &Session,
        file: &str,
        (was, whole): (&str, &str),
        told: bool,
    ) -> Result<Written, Fault> {
        let said = DocWritten {
            id: file.to_owned(),
            print: self.prints(now, file).told(whole),
            #[cfg(tisty_flag = "plugin_api_next")]
            entry: None,
        };
        Ok(Written {
            said: json(&said)?,
            doc: file.to_owned(),
            stirred: vec![Stirred::of(file, was, whole)],
            told,
            task: None,
        })
    }

    fn fault_of(&self, now: &Session, file: &str, fault: Fault) -> Fault {
        match (fault.why, docs::read(&now.paths.docs(), file)) {
            (Refused::Changed, Ok(is)) => Fault {
                reason: fault.reason,
                ..Fault::changed(self.prints(now, file).told(&is))
            },
            _ => fault,
        }
    }

    fn prints(&self, now: &Session, file: &str) -> Prints<'_> {
        Prints::of(now, self.record, file)
    }

    fn signing<T>(
        &self,
        now: &mut Session,
        whose: Whose,
        run: impl FnOnce(&mut Session) -> T,
    ) -> T {
        match whose {
            Whose::Plugin => {
                now.words_from(self.from(None), |now| now.as_plugin(&self.record.id, run))
            }
            Whose::Person => {
                now.words_from(self.from(Some(Way::Sheet(self.record.id.clone()))), run)
            }
        }
    }

    fn from(&self, way: Option<Way>) -> Whence {
        Whence {
            way,
            talks: self.talks,
        }
    }
}

// What the person writes on a wall of notes is theirs, whether it is the sheet of ideas or a document seen as one.
fn shown_as<'a>(class: &'a str, body: &str) -> &'a str {
    match class == policy::DOC && front::noted(body) {
        true => policy::IDEAS,
        false => class,
    }
}

// Told in full, as the sheet of a day names it: "2026-12" or a time with it is no day.
fn day_said(said: &str) -> Option<jiff::civil::Date> {
    said.parse()
        .ok()
        .filter(|day: &jiff::civil::Date| day.to_string() == said)
}

pub(crate) fn body(said: &str) -> Result<&str, Fault> {
    if said.len() as u64 > BODY_AT_MOST {
        return Err(Refused::TooBig.into());
    }
    match said.trim().is_empty() || !plain(said) {
        true => Err(Fault::invalid("text")),
        false => Ok(said),
    }
}

impl<'a> Asked<'a> {
    fn of(
        session: &'a Mutex<Session>,
        record: &'a Installed,
        hand: &'a Hand,
        stopped: &'a dyn Fn() -> bool,
    ) -> Self {
        Self {
            session,
            record,
            hand,
            stopped,
            opens: PERMISSION,
            about: None,
        }
    }

    fn rewritten(&self, asked: &DocsUpdate) -> Result<Written, Fault> {
        let will = body(&asked.text)?;
        let id = asked.id.as_str();
        self.changed(id, |now, was| {
            self.prints(now, id).stands(&asked.print, was)?;
            Ok(will.to_owned())
        })
    }

    fn appended(&self, asked: &DocsAppend) -> Result<Written, Fault> {
        let more = body(&asked.text)?;
        self.changed(asked.id.as_str(), |_, was| {
            // Only the permission to add over that very folder opens one that an assistant obeys.
            #[cfg(tisty_flag = "plugin_api_next")]
            if self.opens == tisty_plugin::bridge::ADD && agents::claimed(was) {
                return Err(shown_first());
            }
            Ok(docs::appended(was, more))
        })
    }

    fn changed(
        &self,
        id: &str,
        make: impl FnOnce(&Session, &str) -> Result<String, Fault>,
    ) -> Result<Written, Fault> {
        let (mut now, alone) = held_alone(self.session).map_err(refused)?;
        let change = self.judged(&now, id, Ideas::AsTheyAre, |was| make(&now, was))?;
        let whose = self.whose(shown_as(change.class, &change.was), &change.file);
        self.put(&mut now, alone, change, whose)
    }

    fn judged(
        &self,
        now: &Session,
        id: &str,
        ideas: Ideas,
        make: impl FnOnce(&str) -> Result<String, Fault>,
    ) -> Result<Change, Fault> {
        let judging = Judging {
            record: self.record,
            opens: self.opens,
            stopped: self.stopped,
            #[cfg(tisty_flag = "plugin_api_next")]
            shown: false,
        };
        judging.judged(now, id, ideas, make)
    }

    fn put(
        &self,
        now: &mut Session,
        alone: docs::Alone,
        change: Change,
        whose: Whose,
    ) -> Result<Written, Fault> {
        self.rewrite(now, &alone, change, whose, Keeps::AsAlways)
    }

    fn rewrite(
        &self,
        now: &mut Session,
        alone: &docs::Alone,
        change: Change,
        whose: Whose,
        keeps: Keeps,
    ) -> Result<Written, Fault> {
        self.by().rewrite(now, alone, change, whose, keeps)
    }

    fn by(&self) -> By<'_> {
        By {
            record: self.record,
            talks: self.hand.talked || converses(self.record),
        }
    }

    fn written(
        &self,
        now: &Session,
        file: &str,
        says: (&str, &str),
        told: bool,
    ) -> Result<Written, Fault> {
        self.by().written(now, file, says, told)
    }

    fn prints(&self, now: &Session, file: &str) -> Prints<'a> {
        Prints::of(now, self.record, file)
    }

    fn moved(&self, asked: &DocsMoveEntry) -> Result<Written, Fault> {
        #[cfg(tisty_flag = "plugin_api_next")]
        let Some((kind, named)) = self.way_of(asked)? else {
            return self.reordered(asked);
        };
        #[cfg(not(tisty_flag = "plugin_api_next"))]
        let (kind, named) = (asked.kind, asked.heading.as_str());
        let to = asked.to.0.as_ref().map(|to| to.as_str());
        let today = crate::today();
        let day = match (kind, to) {
            (EntryGoes::Diary, Some(day)) => day_said(day)
                .filter(|day| *day <= today)
                .ok_or_else(|| Fault::invalid("to"))?,
            _ => today,
        };
        match (kind, to) {
            (EntryGoes::Doc, None) => {
                return Err(Fault::invalid("to"));
            }
            (EntryGoes::Doc, Some(to)) if to == asked.doc.as_str() => {
                return Err(Refused::Unfit.into());
            }
            _ => {}
        }
        if kind == EntryGoes::Task {
            let_in(self.record.clone(), Method::TasksCreate)?;
        }
        let (mut now, alone) = held_alone(self.session).map_err(refused)?;
        let mut entry = None;
        let leaving = self.judged(&now, asked.doc.as_str(), Ideas::AsTheyAre, |was| {
            #[cfg(tisty_flag = "plugin_api_next")]
            let named = match named {
                placed::Way::Heading(named) => named,
                placed::Way::Entry(one) => {
                    let (found, left) = self.leaving(&now, asked, one, was)?;
                    entry = Some(found);
                    return Ok(left);
                }
            };
            self.prints(&now, asked.doc.as_str())
                .stands(&asked.print, was)?;
            let found = one_entry(was, named, asked.text.0.as_deref())?;
            let left = brainstorm::without(was, &found).ok_or(Refused::Failed)?;
            entry = Some(found);
            Ok(left)
        })?;
        let entry = entry.ok_or(Refused::Failed)?;
        let by_entries =
            kinds::declared(leaving.class).is_some_and(|one| one.write.mode == Mode::AppendEntries);
        if !by_entries && !front::noted(&leaving.was) {
            return Err(Refused::Unfit.into());
        }
        let whose = self.whose(shown_as(leaving.class, &leaving.was), &leaving.file);
        let arrived = match (kind, to) {
            (EntryGoes::Task, list) => {
                drop(alone);
                let words = brainstorm::parted(&entry).text;
                self.to_a_task(&mut now, &words, &leaving.file, list, whose)
            }
            (EntryGoes::Doc, to) => {
                let filed = brainstorm::filed(&entry.text, &entry.heading);
                let to = to.unwrap_or_default();
                let change = self.judged(&now, to, Ideas::Arriving, |was| {
                    Ok(docs::appended(was, &filed))
                })?;
                if kinds::declared(change.class).is_some() {
                    return Err(Refused::Unfit.into());
                }
                now.taken_from(&leaving.file, |now| self.put(now, alone, change, whose))
            }
            (EntryGoes::Diary, _) => {
                self.to_the_diary(&mut now, alone, (&entry, &leaving.file), day, whose)
            }
        }?;
        let root = now.paths.docs();
        #[cfg(tisty_flag = "plugin_api_next")]
        let (from, was, will) = (
            leaving.file.clone(),
            leaving.was.clone(),
            leaving.will.clone(),
        );
        let left =
            docs::hold(&root).and_then(|alone| self.put(&mut now, alone, leaving, whose).ok());
        let said = EntryMoved {
            id: arrived.doc.clone(),
            removed: left.is_some(),
            title: arrived.task.as_ref().map(|made| made.title.clone()),
            #[cfg(tisty_flag = "plugin_api_next")]
            print: self
                .prints(&now, &from)
                .told(left.as_ref().map_or(&was, |_| &will)),
            #[cfg(tisty_flag = "plugin_api_next")]
            entry: None,
        };
        Ok(Written {
            said: json(&said)?,
            stirred: arrived
                .stirred
                .into_iter()
                .chain(left.into_iter().flat_map(|one| one.stirred))
                .collect(),
            ..arrived
        })
    }

    fn to_a_task(
        &self,
        now: &mut Session,
        text: &str,
        file: &str,
        list: Option<&str>,
        whose: Whose,
    ) -> Result<Written, Fault> {
        let pass = let_in(self.record.clone(), Method::TasksCreate)?;
        let persons = whose == Whose::Person;
        let from = self.from(persons.then(|| Way::Sheet(self.record.id.clone())));
        let made = now.words_from(from, |now| {
            crate::plugins::asking::tasks::from_an_entry(now, &pass, text, file, list, persons)
        })?;
        Ok(Written {
            said: Value::Null,
            doc: made.id.to_string(),
            stirred: Vec::new(),
            told: whose.told(),
            task: Some(made),
        })
    }

    fn to_the_diary(
        &self,
        now: &mut Session,
        alone: docs::Alone,
        (entry, from): (&Idea, &str),
        day: jiff::civil::Date,
        whose: Whose,
    ) -> Result<Written, Fault> {
        if !class_reached(&now.state, self.record, policy::DIARY) {
            return Err(Refused::Missing.into());
        }
        let root = now.paths.docs();
        // Today's page is made when there is none; another day's is the person's to begin.
        let begun = diary::book_of(&root, &now.state, day.year())
            .and_then(|book| diary::page_of(&now.state, book.id, day.month()))
            .is_some();
        if day != crate::today() && !begun {
            return Err(Refused::Missing.into());
        }
        let (page, was) = self.signing(now, whose, |now| -> Result<_, Fault> {
            let page = crate::answers::diary::opening(now, &alone, day)
                .map_err(refused)?
                .page;
            kept_inside(now, &page)?;
            let was = docs::read(&root, &page).unwrap_or_default();
            now.taken_from(from, |now| {
                crate::answers::diary::filing(now, alone, &entry.text, &entry.heading, day)
            })
            .map_err(refused)?;
            Ok((page, was))
        })?;
        let whole = docs::read(&root, &page).unwrap_or_else(|_| was.clone());
        self.written(now, &page, (&was, &whole), whose.told())
    }

    fn unflagged(&self, asked: DocsUnflag) -> Result<Written, Fault> {
        let id = asked.doc.as_str();
        let idea = Idea {
            heading: asked.heading,
            text: asked.text,
        };
        let mut now = crate::held(self.session);
        let kept = doc_named(&now.state, id)
            .filter(|kept| doc_writable(&now.state, self.record, kept))
            .ok_or(Refused::Missing)?;
        writable(&now.state, &kept.file).map_err(refused)?;
        if !kept.ideas_flagged.iter().any(|one| one.idea == idea) {
            return Err(Refused::Missing.into());
        }
        let root = now.paths.docs();
        let class = policy::class_held(&root, &now.state, kept);
        let file = kept.file.clone();
        let whole = docs::read(&root, &file).map_err(unread)?;
        if (self.stopped)() {
            return Err(Refused::Cancelled.into());
        }
        let whose = self.whose(shown_as(class, &whole), &file);
        let lift = |now: &mut Session| crate::answers::brainstorming::unflagging(now, &file, idea);
        self.signing(&mut now, whose, lift).map_err(refused)?;
        self.written(&now, &file, (&whole, &whole), whose.told())
    }

    fn added(&self, asked: &DocsAddEntry) -> Result<Written, Fault> {
        #[cfg(not(tisty_flag = "plugin_api_next"))]
        let kind = asked.kind.as_str();
        #[cfg(tisty_flag = "plugin_api_next")]
        let kind = match self.kind_or_doc(asked)? {
            placed::Into::Kind(kind) => kind,
            placed::Into::Doc(doc) => return self.added_to(doc, asked),
        };
        let declared = kinds::declared(kind).ok_or_else(|| Fault::invalid("kind"))?;
        let class = declared.kind.as_str();
        let dated = match declared.write.mode {
            Mode::AppendDated => true,
            Mode::AppendEntries => false,
            Mode::Free | Mode::None => return Err(Refused::Unfit.into()),
        };
        let words = body(&asked.text)?;
        let note = match asked.note && !dated {
            true => return Err(Fault::invalid("note")),
            false => asked.note,
        };
        let most = match &declared.entries {
            Some(entries) => Some(entries.at_most),
            None => note.then_some(brainstorm::IDEA_AT_MOST),
        };
        if most.is_some_and(|most| too_long(words, most)) {
            return Err(Refused::TooBig.into());
        }
        let title = match asked.title.0.as_ref().map(|title| title.as_str()) {
            Some(title) if title.chars().any(char::is_control) => {
                return Err(Fault::invalid("title"));
            }
            Some(title) => title,
            None if !dated => return Err(Fault::invalid("title")),
            None => "",
        };
        let (mut now, alone) = held_alone(self.session).map_err(refused)?;
        if !class_reached_by(&now.state, self.record, class, self.opens) {
            return Err(Refused::Missing.into());
        }
        if (self.stopped)() {
            return Err(Refused::Cancelled.into());
        }
        let root = now.paths.docs();
        let (now_here, roll) = (jiff::ZonedDateTime::now(), brainstorm::roll());
        let at = now_here.datetime();
        let whose = self.whose_new(class, words);
        // On the page of a day nothing else tells its words from the person's own.
        let signed = (dated && !note && declared.write.signed && whose == Whose::Plugin)
            .then(|| assistant_notes::signed_by(&self.record.name, &now_here, words));
        let words = signed.as_deref().unwrap_or(words);
        let make = |now: &mut Session| -> Result<(String, String), Fault> {
            match dated {
                true => {
                    let day = at.date();
                    let page = crate::answers::diary::opening(now, &alone, day)
                        .map_err(refused)?
                        .page;
                    kept_inside(now, &page)?;
                    let was = docs::read(&root, &page).unwrap_or_default();
                    self.about.map_or(Ok(()), |tell| tell(&page, &was))?;
                    match note {
                        true => crate::answers::diary::sticking(now, alone, words, at, roll),
                        false => crate::answers::diary::writing(now, alone, words, day),
                    }
                    .map_err(refused)?;
                    Ok((page, was))
                }
                false => {
                    let known = now.brainstorm.clone();
                    let sheet = brainstorm::find(&root, &now.state, known.as_deref(), true)
                        .map(|(kept, body)| (kept.file.clone(), body));
                    let (file, was) = match sheet {
                        Some((file, body)) => {
                            kept_inside(now, &file)?;
                            (file, body)
                        }
                        None => {
                            self.sheet_free(now, &root)?;
                            Default::default()
                        }
                    };
                    self.about.map_or(Ok(()), |tell| tell(&file, &was))?;
                    let made =
                        crate::answers::brainstorming::jotting(now, alone, words, title, at, roll)
                            .map_err(refused)?;
                    Ok((made.file, was))
                }
            }
        };
        let made = match self.hand.wrote(&asked.text) {
            true => now.words_from(self.from(Some(Way::Typed)), |now| {
                self.signing(now, whose, make)
            }),
            false => self.signing(&mut now, whose, make),
        };
        let (file, was) = made.map_err(|fault| match fault.why {
            // The document can hold no more, whatever the length of what was sent.
            Refused::TooBig => Refused::Unfit.into(),
            _ => fault,
        })?;
        // It is written already: refused for the look back, it would be written again.
        let whole = docs::read(&root, &file).unwrap_or_else(|_| was.clone());
        #[cfg(tisty_flag = "plugin_api_next")]
        {
            let mut written = self.written(&now, &file, (&was, &whole), whose.told())?;
            written.said["entry"] = json(&self.came(&now, &file, &was, &whole))?;
            Ok(written)
        }
        #[cfg(not(tisty_flag = "plugin_api_next"))]
        self.written(&now, &file, (&was, &whole), whose.told())
    }

    // One that cannot be read now is still the sheet of ideas: it is waited for, and no second one made.
    fn sheet_free(&self, now: &Session, root: &Path) -> Result<(), Fault> {
        let last = now.brainstorm.as_deref();
        let held = now
            .state
            .docs
            .values()
            .filter(|one| one.page_of.is_none() && !now.state.held_away(one))
            .filter(|one| one.brainstorm || last == Some(one.file.as_str()))
            .filter_map(|one| docs::read(root, &one.file).err())
            .find(tisty_core::Error::held_open);
        held.map_or(Ok(()), |why| Err(unread(why)))
    }

    fn created(&self, asked: &DocsCreate) -> Result<Written, Fault> {
        let seed = body(&asked.text)?;
        #[cfg(tisty_flag = "plugin_api_next")]
        if agents::claimed(seed)
            && tisty_plugin::bridge::holds_root(
                self.record,
                tisty_plugin::bridge::ADD,
                Root::Agents,
            )
        {
            return Err(shown_first());
        }
        if agents::claimed(seed) || !own_kinds(seed, &self.record.id) {
            return Err(Refused::Unfit.into());
        }
        let folder = asked.folder.0.map(|at| at.0);
        let mut now = crate::held(self.session);
        let folders = folders_up(&now.state, folder);
        let target = Target::Doc {
            folders: &folders,
            root: folder
                .filter(|at| agents::holds_folder(&now.state, *at))
                .map(|_| Root::Agents),
            held_back: false,
            kind: Kind::DOC,
        };
        let reached = |one: &str| reaches(self.record, one, target);
        #[cfg(tisty_flag = "plugin_api_next")]
        let reached = |one: &str| reached(one) || reached(tisty_plugin::bridge::ADD);
        if !reached(PERMISSION) || folder.is_some_and(|at| !now.state.folders.contains_key(&at)) {
            return Err(Refused::Missing.into());
        }
        if let Some(at) = folder {
            crate::folder_open(&now.state, at, true).map_err(refused)?;
        }
        crate::answers::placing::may_make(&now, folder, None, Making::Doc)
            .map_err(|_| Refused::Unfit)?;
        if (self.stopped)() {
            return Err(Refused::Cancelled.into());
        }
        #[cfg(tisty_flag = "plugin_api_next")]
        if asked.only_tries() {
            return Ok(Written::nothing());
        }
        let made = self
            .signing(&mut now, Whose::Plugin, |now| {
                made_with(now, folder, None, seed)
            })
            .map_err(refused)?;
        self.written(&now, &made.id, ("", &docs::settled(seed)), true)
    }

    fn signing<T>(
        &self,
        now: &mut Session,
        whose: Whose,
        run: impl FnOnce(&mut Session) -> T,
    ) -> T {
        self.by().signing(now, whose, run)
    }

    fn from(&self, way: Option<Way>) -> Whence {
        self.by().from(way)
    }

    // The same for every plugin: a hand in the sheet the person chose it for, with that very document in view.
    fn whose(&self, class: &str, file: &str) -> Whose {
        self.whose_when(
            class,
            self.pressed(class) && self.hand.doc.as_deref() == Some(file),
        )
    }

    // A new entry has no place in view yet: it is theirs by the same hand, or as the very words of their capture.
    fn whose_new(&self, class: &str, said: &str) -> Whose {
        self.whose_when(class, self.pressed(class) || self.hand.wrote(said))
    }

    fn pressed(&self, class: &str) -> bool {
        self.hand.chosen && self.hand.sheet.as_deref() == Some(class)
    }

    fn whose_when(&self, class: &str, theirs: bool) -> Whose {
        match theirs && kinds::declared(class).is_some_and(|one| one.write.persons) {
            true => Whose::Person,
            false => Whose::Plugin,
        }
    }
}

fn one_entry(body: &str, heading: &str, text: Option<&str>) -> Result<Idea, Fault> {
    let mut named = brainstorm::ideas_on(body);
    named.retain(|one| one.heading == heading);
    named.dedup();
    let several = named.len() > 1;
    if several {
        let asked = text.map(|said| said.trim_matches(tisty_markdown::is_blank));
        named.retain(|one| Some(one.text.as_str()) == asked);
        named.truncate(1);
    }
    let one = named.pop().ok_or(match several {
        true => Refused::Unfit,
        false => Refused::Missing,
    })?;
    match one.text.is_empty() {
        true => Err(Refused::Unfit.into()),
        false => Ok(one),
    }
}

fn kept_inside(now: &Session, file: &str) -> Result<(), Refused> {
    match linked_to(&now.paths, file) {
        true => Err(Refused::Unfit),
        false => Ok(()),
    }
}

fn too_long(entry: &str, most: usize) -> bool {
    entry.trim().chars().count() > most
}

fn longer(was: &str, will: &str, most: usize) -> bool {
    let had = brainstorm::ideas_on(was);
    brainstorm::ideas_on(will)
        .iter()
        .any(|one| too_long(&one.text, most) && !had.iter().any(|old| old.text == one.text))
}

fn plain(said: &str) -> bool {
    !said
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
}

pub(crate) fn class_reached(state: &State, record: &Installed, class: &str) -> bool {
    class_reached_by(state, record, class, PERMISSION)
}

fn class_reached_by(
    state: &State,
    record: &Installed,
    class: &str,
    permission: &'static str,
) -> bool {
    let of_class =
        |kept: &&Kept| kept.page_of.is_none() && policy::class_unread(state, kept) == class;
    let mut there = state.papers().filter(of_class).peekable();
    if there.peek().is_some() {
        return there.all(|kept| doc_judged(state, record, kept, permission, false));
    }
    let seen = match policy::of(state, class).plugins {
        Plugins::Visible => Seen::Visible,
        Plugins::Own => Seen::Own,
        Plugins::Hidden => Seen::Hidden,
    };
    let types = [class.to_owned()];
    let kind = Kind {
        seen,
        types: &types,
    };
    let target = Target::Doc {
        folders: &[],
        root: None,
        held_back: false,
        kind,
    };
    reaches(record, permission, target)
}

pub(crate) fn refused(why: Refusal) -> Fault {
    let near = match why.code {
        "documentLocked" | "documentAway" | "folderAwayHolds" => Refused::Locked,
        "diaryBehind" => Refused::Behind,
        "documentMoved" => Refused::Changed,
        "documentTooLong" => Refused::TooBig,
        "documentBeingWritten" | "documentHeldOpen" | "storeBusy" => Refused::Busy,
        "untitled" | "ideaTooLong" => Refused::Invalid,
        "noSuchDoc" | "inTrash" | "noSuchFolder" => return Refused::Missing.into(),
        _ => return told(why),
    };
    because(near, why)
}

#[cfg(test)]
#[path = "plugin_docs_test.rs"]
mod tests;
