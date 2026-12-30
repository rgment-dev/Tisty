use std::path::Path;
use std::sync::Mutex;

use serde_json::Value;
use tisty_core::State;
use tisty_core::api::documents::diary;
use tisty_core::api::documents::docs::{self, BODY_AT_MOST};
use tisty_core::api::documents::entries::{self, At, By, Unchanged};
use tisty_core::api::documents::history;
use tisty_core::api::documents::kinds::{self, Mode, Rewrite};
use tisty_core::api::documents::places::Making;
use tisty_core::api::documents::policy::{self, Plugins};
use tisty_core::api::links::brainstorm;
use tisty_core::api::syncing::agents::{self, Card};
use tisty_core::api::tasks::assistant_notes;
use tisty_core::api::tasks::herald::Happening;
use tisty_core::event::{Idea, Way, Whence};
use tisty_core::model::{Kept, TaskId};
use tisty_markdown::front;
use tisty_plugin::bridge::{Kind, Method, Seen, Target, holds_root, reaches};
use tisty_plugin::calls::docs::{
    DocWritten, DocsAddEntry, DocsAppend, DocsCreate, DocsDeleteEntry, DocsMoveEntry, DocsUnflag,
    DocsUpdate, DocsUpdateEntry, EntryGoes, EntryMoved,
};
use tisty_plugin::calls::{Fault, Lacks, read};
use tisty_plugin::keeping::Chosen;
use tisty_plugin::manifest::Root;
use tisty_plugin::record::Installed;

use crate::answers::laying::held_alone;
use crate::answers::papers::{book_of, made_with, named_anew, unwritten, writable};
use crate::plugin_bridge::Approved;
use crate::plugin_bridge::proposed::{Looked, asked_in_part};
use crate::plugin_bridge::why::{because, told, unread};
use crate::plugin_bridge::{
    Refused, admitted, caught_up, class_kept, doc_judged, doc_named, doc_within, doc_writable,
    folders_up, json, linked_to, own_kinds,
};
use crate::plugin_capture::Captures;
use crate::plugin_sheets::Sheets;
use crate::to_window::{ToWindow, wrote_beyond, wrote_in};
use crate::viewing::Stirred;
use crate::{Refusal, Session};

#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugin_docs_many.rs"]
pub mod many;

pub const PERMISSION: &str = "docs.write";

const CONVERSES: &str = "talks.open";

/// Whether what this plugin writes may be what an agent told it, now or before the person took that back.
pub fn converses(record: &Installed) -> bool {
    crate::plugin_talked::talked(&record.id) || tisty_plugin::bridge::holds(record, CONVERSES)
}

/// What the person did right before a write, as the window saw it: it tells whose words they are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hand {
    /// The type of the sheet they pressed or typed in, once for each write.
    pub sheet: Option<String>,
    /// Whether the plugin is the one they chose for that type.
    pub chosen: bool,
    /// What they last wrote in the quick capture for this plugin.
    pub captured: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Whose {
    /// The person's own, as if Tisty had written it.
    Person,
    /// The person's own through a plugin of someone else: they are told, and what it said before stays.
    Through,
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
        self != Self::Person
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
    caught_up(session)?;
    let said = Asked {
        session,
        record,
        opens: PERMISSION,
        hand,
        stopped,
    };
    let written = match method {
        Method::DocsUpdate => said.rewritten(&read(args)?),
        Method::DocsAppend => said.appended(&read(args)?),
        Method::DocsAddEntry => said.added(&read(args)?),
        Method::DocsCreate => said.created(&read(args)?),
        Method::DocsUnflag => said.unflagged(read(args)?),
        Method::DocsMoveEntry => said.moved(&read(args)?),
        Method::DocsUpdateEntry => said.corrected(&read(args)?),
        Method::DocsDeleteEntry => said.deleted(&read(args)?),
        _ => Err(Refused::Unknown.into()),
    }?;
    let _ = caught_up(session);
    Ok(written)
}

/// The lines of an entry the person is asked to take out: nothing goes until `call` is made with their yes.
pub fn leaving(
    session: &Mutex<Session>,
    record: &Installed,
    args: &Value,
    hand: &Hand,
    stopped: &dyn Fn() -> bool,
) -> Result<Looked, Fault> {
    admitted(record, Method::DocsDeleteEntry)?;
    caught_up(session)?;
    let said = Asked {
        session,
        record,
        opens: PERMISSION,
        hand,
        stopped,
    };
    said.shown(&read(args)?)
}

fn keeps_notes(asked: &DocsDeleteEntry) -> bool {
    asked.keep_notes.0 == Some(true)
}

fn whole_when_notes_stay(asked: &DocsDeleteEntry) -> Result<(), Fault> {
    let piece = At::read(asked.entry.as_str()).is_some_and(|at| at.piece.is_some());
    match keeps_notes(asked) && piece {
        true => Err(Fault::invalid("keepNotes")),
        false => Ok(()),
    }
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
            let told = crate::plugin_tasks::Told {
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

pub fn handed(app: &tauri::AppHandle, record: &Installed, sheet: Option<&str>) -> Hand {
    use tauri::Manager;
    let chosen = sheet.is_some_and(|kind| {
        let private = crate::held(&app.state::<Mutex<Session>>()).paths.private();
        let (sheets, approved) = (app.state::<Sheets>(), app.state::<Approved>());
        sheets.chose(&approved, &Chosen::read(&private), kind, record)
    });
    Hand {
        sheet: sheet.map(str::to_owned),
        chosen,
        captured: app.state::<Captures>().last(&record.id),
    }
}

/// The person said yes to the entry they were shown: it is judged again, and one that moved refuses.
#[tauri::command]
pub async fn plugin_entry_yes(
    window: tauri::WebviewWindow,
    approved: tauri::State<'_, Approved>,
    id: String,
    args: Value,
    hand: String,
) -> crate::Answer<Value> {
    use tauri::Manager;
    crate::plugin_capture::only(&window, "main")?;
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
}

/// Whether a plugin may change what this document says at all, whatever it would say. One written for an assistant opens
/// only with `through`, a permission given over that very folder; given over all or over another, it stays shut.
pub(crate) fn open_to_change(
    now: &Session,
    through: Option<(&Installed, &str)>,
    kept: &Kept,
) -> Result<Opened, Fault> {
    let opened = match agents::owns(&now.paths.docs(), &now.state, kept) {
        false => Opened::AsAny,
        true if through.is_some_and(|(record, one)| holds_root(record, one, Root::Agents)) => {
            Opened::ForAgents
        }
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
        Opened::ForAgents => claimed[0] == claimed[1] && taken_alike(was, will),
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

impl Asked<'_> {
    fn rewritten(&self, asked: &DocsUpdate) -> Result<Written, Fault> {
        let will = body(&asked.text)?;
        self.changed(asked.id.as_str(), |was| {
            let print = docs::print_of_text(was);
            match print == asked.print {
                true => Ok(will.to_owned()),
                false => Err(Fault::changed(print)),
            }
        })
    }

    fn appended(&self, asked: &DocsAppend) -> Result<Written, Fault> {
        let more = body(&asked.text)?;
        self.changed(asked.id.as_str(), |was| Ok(docs::appended(was, more)))
    }

    fn changed(
        &self,
        id: &str,
        make: impl FnOnce(&str) -> Result<String, Fault>,
    ) -> Result<Written, Fault> {
        let (mut now, alone) = held_alone(self.session).map_err(refused)?;
        let change = self.judged(&now, id, Ideas::AsTheyAre, make)?;
        let whose = self.whose(shown_as(change.class, &change.was));
        self.put(&mut now, alone, change, whose)
    }

    fn corrected(&self, asked: &DocsUpdateEntry) -> Result<Written, Fault> {
        let said = body(&asked.text)?;
        self.in_place(
            (asked.id.as_str(), &asked.print, asked.entry.as_str()),
            Keeps::AsAlways,
            |was, by, at| entries::corrected(was, by, at, said),
        )
    }

    fn deleted(&self, asked: &DocsDeleteEntry) -> Result<Written, Fault> {
        whole_when_notes_stay(asked)?;
        self.in_place(
            (asked.id.as_str(), &asked.print, asked.entry.as_str()),
            Keeps::EveryOne,
            |was, by, at| match keeps_notes(asked) {
                true => entries::without_words(was, by, at.entry),
                false => entries::without(was, by, at),
            },
        )
    }

    fn in_place(
        &self,
        asked: (&str, &str, &str),
        keeps: Keeps,
        make: impl FnOnce(&str, By, At) -> Result<String, Unchanged>,
    ) -> Result<Written, Fault> {
        let (mut now, alone) = held_alone(self.session).map_err(refused)?;
        let change = self.changing(&now, asked, make)?;
        let whose = self.whose(shown_as(change.class, &change.was));
        self.rewrite(&mut now, &alone, change, whose, keeps)
    }

    fn changing(
        &self,
        now: &Session,
        (id, print, entry): (&str, &str, &str),
        make: impl FnOnce(&str, By, At) -> Result<String, Unchanged>,
    ) -> Result<Change, Fault> {
        if self.hand.sheet.is_none() {
            return Err(Refused::Lacks(Lacks::GESTURE).into());
        }
        let at = At::read(entry).ok_or_else(|| Fault::invalid("entry"))?;
        let kept = doc_named(&now.state, id);
        let class = kept.map_or(policy::DOC, |kept| policy::class_unread(&now.state, kept));
        // The page of a year only holds its months.
        if class == policy::DIARY && kept.is_some_and(|kept| kept.page_of.is_none()) {
            return Err(Refused::Unfit.into());
        }
        self.judged(now, id, Ideas::InPlace, |was| {
            let said = docs::print_of_text(was);
            if said != print {
                return Err(Fault::changed(said));
            }
            make(was, By::of(class, was), at).map_err(|why| match why {
                Unchanged::Gone => Refused::Missing.into(),
                Unchanged::Breaks => Refused::Unfit.into(),
                Unchanged::Whole => Fault::invalid("keepNotes"),
            })
        })
    }

    fn shown(&self, asked: &DocsDeleteEntry) -> Result<Looked, Fault> {
        whole_when_notes_stay(asked)?;
        let now = crate::held(self.session);
        let id = asked.id.as_str();
        let mut goes = String::new();
        self.changing(
            &now,
            (id, &asked.print, asked.entry.as_str()),
            |was, by, at| {
                if keeps_notes(asked) {
                    goes = entries::shown_words(was, by, at.entry)?;
                    return entries::without_words(was, by, at.entry);
                }
                goes = entries::shown(was, by, at)?;
                entries::without(was, by, at)
            },
        )?;
        let title = doc_named(&now.state, id).and_then(|kept| kept.title.clone());
        let sides = (Some(goes.as_bytes()), None);
        Ok(asked_in_part("", "strikes", Path::new(""), title, sides))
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
        let opened = open_to_change(now, None, kept)?;
        let class = policy::class_held(&root, &now.state, kept);
        let file = kept.file.clone();
        let was = docs::read(&root, &file).map_err(unread)?;
        let will = docs::settled(&make(&was)?);
        if will.len() as u64 > BODY_AT_MOST {
            return Err(Refused::TooBig.into());
        }
        stays_as_it_is(opened, class, (&was, &will), ideas)?;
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

    fn put(
        &self,
        now: &mut Session,
        alone: docs::Alone,
        change: Change,
        whose: Whose,
    ) -> Result<Written, Fault> {
        let Change {
            file,
            was,
            will,
            class,
        } = change;
        let root = now.paths.docs();
        let print = docs::print_of_text(&was);
        if whose != Whose::Person {
            let change = Change {
                file,
                was,
                will,
                class,
            };
            return self.rewrite(now, &alone, change, whose, Keeps::AsAlways);
        }
        self.signing(now, whose, |now| {
            crate::answers::papers::written_open(
                now,
                alone,
                file.clone(),
                will.clone(),
                None,
                Some(print),
            )
        })
        .map_err(|why| fault_of(&root, &file, refused(why)))?;
        let whole = docs::read(&root, &file).unwrap_or(will);
        written(&file, &was, &whole, false)
    }

    // What it said before is kept first, and as before this plugin when the words came through one of someone else.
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
        let root = now.paths.docs();
        let print = docs::print_of_text(&was);
        let through = whose
            .told()
            .then(|| tisty_core::api::mcp::agent::through_plugin(&self.record.id));
        let by = history::Writer::now(now.paths.data(), through);
        let by = match keeps {
            Keeps::AsAlways => by,
            Keeps::EveryOne => by.always(),
        };
        let made = docs::rewrite(alone, &by, &file, &will, &print)
            .map_err(|why| fault_of(&root, &file, refused(unwritten(why))))?;
        let docs::Rewrite::Made { whole, .. } = made else {
            return Err(fault_of(&root, &file, Refused::Changed.into()));
        };
        let hand = match whose {
            Whose::Plugin => None,
            _ => crate::signing(&now.state),
        };
        self.signing(now, whose, |now| {
            now.corpus.forget(&file);
            let title = docs::titled(&whole);
            let book = book_of(now, &file, &title);
            now.retell(&file, &whole, hand);
            named_anew(now, alone, book, &file, &title);
        });
        written(&file, &was, &whole, whose.told())
    }

    fn moved(&self, asked: &DocsMoveEntry) -> Result<Written, Fault> {
        let to = asked.to.0.as_ref().map(|to| to.as_str());
        let today = crate::today();
        let day = match (asked.kind, to) {
            (EntryGoes::Diary, Some(day)) => day_said(day)
                .filter(|day| *day <= today)
                .ok_or_else(|| Fault::invalid("to"))?,
            _ => today,
        };
        match (asked.kind, to) {
            (EntryGoes::Doc, None) => {
                return Err(Fault::invalid("to"));
            }
            (EntryGoes::Doc, Some(to)) if to == asked.doc.as_str() => {
                return Err(Refused::Unfit.into());
            }
            _ => {}
        }
        if asked.kind == EntryGoes::Task {
            crate::plugin_tasks::writes(self.record)?;
        }
        let (mut now, alone) = held_alone(self.session).map_err(refused)?;
        let mut entry = None;
        let leaving = self.judged(&now, asked.doc.as_str(), Ideas::AsTheyAre, |was| {
            let print = docs::print_of_text(was);
            if print != asked.print {
                return Err(Fault::changed(print));
            }
            let found = one_entry(was, &asked.heading, asked.text.0.as_deref())?;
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
        let whose = self.whose(shown_as(leaving.class, &leaving.was));
        let arrived = match (asked.kind, to) {
            (EntryGoes::Task, list) => {
                drop(alone);
                self.to_a_task(&mut now, &entry.text, &leaving.file, list, whose)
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
        let left =
            docs::hold(&root).and_then(|alone| self.put(&mut now, alone, leaving, whose).ok());
        let said = EntryMoved {
            id: arrived.doc.clone(),
            removed: left.is_some(),
            title: arrived.task.as_ref().map(|made| made.title.clone()),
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
        let persons = whose != Whose::Plugin;
        let from = self.from(persons.then(|| Way::Sheet(self.record.id.clone())));
        let made = now.words_from(from, |now| {
            crate::plugin_tasks::from_an_entry(now, self.record, text, file, list, persons)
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
        written(&page, &was, &whole, whose.told())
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
        let whose = self.whose(shown_as(class, &whole));
        let lift = |now: &mut Session| crate::answers::brainstorming::unflagging(now, &file, idea);
        self.signing(&mut now, whose, lift).map_err(refused)?;
        written(&file, &whole, &whole, whose.told())
    }

    fn added(&self, asked: &DocsAddEntry) -> Result<Written, Fault> {
        let declared =
            kinds::declared(asked.kind.as_str()).ok_or_else(|| Fault::invalid("kind"))?;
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
        if !class_reached(&now.state, self.record, class) {
            return Err(Refused::Missing.into());
        }
        if (self.stopped)() {
            return Err(Refused::Cancelled.into());
        }
        let root = now.paths.docs();
        let (now_here, roll) = (jiff::ZonedDateTime::now(), brainstorm::roll());
        let at = now_here.datetime();
        let whose = self.whose_said(class, Some(words));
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
                    let was = match sheet {
                        Some((file, body)) => {
                            kept_inside(now, &file)?;
                            body
                        }
                        None => {
                            self.sheet_free(now, &root)?;
                            String::new()
                        }
                    };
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
        written(&file, &was, &whole, whose.told())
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
        if !reaches(self.record, PERMISSION, target)
            || folder.is_some_and(|at| !now.state.folders.contains_key(&at))
        {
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
        let made = self
            .signing(&mut now, Whose::Plugin, |now| {
                made_with(now, folder, None, seed)
            })
            .map_err(refused)?;
        written(&made.id, "", &docs::settled(seed), true)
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
            _ => now.words_from(self.from(Some(Way::Sheet(self.record.id.clone()))), run),
        }
    }

    fn from(&self, way: Option<Way>) -> Whence {
        Whence {
            way,
            talks: converses(self.record),
        }
    }

    fn whose(&self, class: &str) -> Whose {
        self.whose_said(class, None)
    }

    // The same for every plugin: a hand in the sheet the person chose it for, or the very words of their capture.
    fn whose_said(&self, class: &str, said: Option<&str>) -> Whose {
        let pressed = self.hand.chosen && self.hand.sheet.as_deref() == Some(class);
        let captured = said.is_some_and(|said| self.hand.wrote(said));
        let theirs = kinds::declared(class).is_some_and(|one| one.write.persons);
        match theirs && (pressed || captured) {
            true if self.record.came_with_tisty() => Whose::Person,
            true => Whose::Through,
            false => Whose::Plugin,
        }
    }
}

fn written(file: &str, was: &str, whole: &str, told: bool) -> Result<Written, Fault> {
    let said = DocWritten {
        id: file.to_owned(),
        print: docs::print_of_text(whole),
    };
    Ok(Written {
        said: json(&said)?,
        doc: file.to_owned(),
        stirred: vec![Stirred::of(file, was, whole)],
        told,
        task: None,
    })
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

fn fault_of(root: &Path, file: &str, fault: Fault) -> Fault {
    match (fault.why, docs::read(root, file)) {
        (Refused::Changed, Ok(now)) => Fault {
            reason: fault.reason,
            ..Fault::changed(docs::print_of_text(&now))
        },
        _ => fault,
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
    let of_class =
        |kept: &&Kept| kept.page_of.is_none() && policy::class_unread(state, kept) == class;
    let mut there = state.papers().filter(of_class).peekable();
    if there.peek().is_some() {
        return there.all(|kept| doc_judged(state, record, kept, PERMISSION, false));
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
    reaches(record, PERMISSION, target)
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
