use std::path::Path;
use std::sync::Mutex;

use serde_json::Value;
use tisty_core::api::documents::diary;
use tisty_core::api::documents::docs::{self, BODY_AT_MOST};
use tisty_core::api::documents::kinds::{self, Mode};
use tisty_core::api::documents::places::Making;
use tisty_core::api::documents::policy;
use tisty_core::api::links::brainstorm;
use tisty_core::api::syncing::agents;
use tisty_core::api::tasks::assistant_notes;
use tisty_core::api::tasks::herald::Happening;
use tisty_core::event::{Idea, Way, Whence};
use tisty_core::model::TaskId;
use tisty_markdown::front;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::docs::{
    DocsAddEntry, DocsAppend, DocsCreate, DocsMoveEntry, DocsUnflag, DocsUpdate, EntryGoes,
    EntryMoved,
};
use tisty_plugin::calls::{Fault, Refused, json, read};
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::manifest::Root;

use crate::answers::laying::held_alone;
use crate::answers::papers::{made_with, writable};
use crate::plugins::Pass;
use crate::plugins::kept::found::{caught_up, doc_named};
use crate::plugins::kept::kinds::own_kinds;
use crate::plugins::kept::linked_book::linked_to;
use crate::plugins::kept::prints::Prints;
use crate::plugins::kept::why::{because, told, unread};
use crate::to_window::{ToWindow, wrote_beyond, wrote_in};
use crate::viewing::Stirred;
use crate::{Refusal, Session};

mod change;
#[cfg(tisty_flag = "plugin_api_next")]
pub mod drafted;
mod entries;
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) mod fields;
mod hand;
#[cfg(tisty_flag = "plugin_api_next")]
pub mod many;
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) mod moving;
mod open;
#[cfg(tisty_flag = "plugin_api_next")]
pub mod placed;
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) mod stood;

use change::{By, Change, Judging, Keeps, Whose};
pub use entries::leaving;
pub use hand::{Hand, HandAt, handed};
pub(crate) use open::Ideas;
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) use open::{SHOWN_FIRST, opens_to_change, shown_first, stays_as_it_is, told_to_agents};

pub const PERMISSION: &str = "docs.write";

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
    pass: &Pass,
    method: Method,
    args: &Value,
    hand: &Hand,
    stopped: &dyn Fn() -> bool,
) -> Result<Written, Fault> {
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::kept::promised::taken(pass.speaks_next(), method, args)?;
    caught_up(session)?;
    let said = Asked {
        #[cfg(tisty_flag = "plugin_api_next")]
        opens: placed::opens(session, pass, method, args),
        ..Asked::of(session, pass, hand, stopped)
    };
    #[cfg_attr(not(tisty_flag = "plugin_api_next"), expect(unused_mut))]
    let mut written = match method {
        Method::DocsUpdate => said.rewritten(&read(args)?),
        Method::DocsAppend => said.appended(&read(args)?),
        #[cfg(tisty_flag = "plugin_api_next")]
        Method::DocsAddEntry => said.added(&placed::entry_asked(pass, args)?),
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
        written.said = crate::plugins::kept::promised::to(pass.speaks_next(), method, written.said);
    }
    let _ = caught_up(session);
    Ok(written)
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Told {
    pub plugin: String,
    pub doc: String,
}

pub fn said(app: &tauri::AppHandle, pass: &Pass, written: Written) -> Value {
    for stirred in written.stirred {
        wrote_in(app, stirred);
    }
    if let Some(Made { id, title }) = written.task {
        wrote_beyond(app);
        if written.told {
            let told = crate::plugins::asking::tasks::Told {
                plugin: pass.id().to_owned(),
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
            plugin: pass.id().to_owned(),
            doc: written.doc,
        };
        let _ = ToWindow::PluginDoc(told).to(app, "main");
    }
    written.said
}

struct Asked<'a> {
    session: &'a Mutex<Session>,
    pass: &'a Pass,
    /// The permission whose reach these documents are judged by.
    opens: &'static str,
    hand: &'a Hand,
    stopped: &'a dyn Fn() -> bool,
    /// Told what a new entry goes to and what it says, right before it is written.
    about: Option<&'a About<'a>>,
}

type About<'a> = dyn Fn(&str, &str) -> Result<(), Fault> + 'a;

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
        pass: &'a Pass,
        hand: &'a Hand,
        stopped: &'a dyn Fn() -> bool,
    ) -> Self {
        Self {
            session,
            pass,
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
            pass: self.pass,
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
            pass: self.pass,
            talks: self.hand.talked || self.pass.converses(),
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
        self.pass.prints(now, file)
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
            self.pass.also(Method::TasksCreate)?;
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
        let pass = self.pass.also(Method::TasksCreate)?;
        let persons = whose == Whose::Person;
        let from = self.from(persons.then(|| Way::Sheet(self.pass.id().to_owned())));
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
        if !self
            .pass
            .reaches_type(&now.state, policy::DIARY, PERMISSION)
        {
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
            .filter(|kept| self.pass.doc_within(&now.state, kept, PERMISSION))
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
        if !self.pass.reaches_type(&now.state, class, self.opens) {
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
            .then(|| assistant_notes::signed_by(self.pass.package_name(), &now_here, words));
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
            && self
                .pass
                .holds_root(tisty_plugin::bridge::ADD, Root::Agents)
        {
            return Err(shown_first());
        }
        if agents::claimed(seed) || !own_kinds(seed, self.pass.id()) {
            return Err(Refused::Unfit.into());
        }
        let folder = asked.folder.0.map(|at| at.0);
        let mut now = crate::held(self.session);
        let reached = |one: &str| self.pass.reaches_into(&now.state, folder, one);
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
pub(crate) mod testing;
#[cfg(test)]
#[path = "writing_test.rs"]
mod tests;
