use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use serde_json::Value;
use tisty_core::api::documents::docs::print_of_text;
use tisty_core::api::documents::history::{self, named};
use tisty_core::api::documents::reached_since::{as_they_went, reached_since};
use tisty_core::api::mcp::agent::from_a_plugin;
use tisty_core::api::mcp::hook_meter::{self, Marks, Period, amiss};
use tisty_core::api::mcp::hook_runs::{self, Call as Run, Calls};
use tisty_core::api::mcp::skill_runs::{By, SkillRun};
use tisty_core::api::programs::scripts;
use tisty_core::api::syncing::agents::{self, Card, Kind};
use tisty_core::api::tasks::seats;
use tisty_core::api::tasks::story::{Chapter, Page, story};
use tisty_core::event::DeviceId;
use tisty_core::model::{DocId, Kept, Task, TaskId};
use tisty_core::{Event, Paths, State};
use tisty_plugin::bridge::{PRIVATE, READ as DOCS, Target, holds, reaches};
use tisty_plugin::calls::activity::{
    Activities, Activity, ActivityDay, ActivityGet, ActivityItem, ActivityNote, ActivityShare,
    Deed, DeedKind, EndShare, FEW_THINGS, FEWER_LATEST, MOST_DAYS, MOST_DAYS_IN_ALL, MOST_LATEST,
    MOST_SHARES, MOST_SLOWEST, RunEnd, RunVersion, ScorePart,
};
use tisty_plugin::calls::things::{MadeBy, Maker, Thing};
use tisty_plugin::calls::{Day, Fault, Refused, read};
use tisty_plugin::record::Installed;

use super::Asked;
use crate::answers::agents_sync::here;
use crate::answers::papers::still_coming;
use crate::answers::skill_meter::{self, Skills};
use crate::answers::skill_names::{Told, borne, next_day};
use crate::answers::tasks::unheld_log;
use crate::answers::user_hooks::{self, HookMeter};
use crate::plugin_bridge::lacks;
use crate::plugin_journal::task_read;
use crate::plugins::asking::versions as past;
use crate::plugins::door::reach::{doc_judged, doc_reached_by, doc_within};
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::found::{doc_named, list_of};
use crate::plugins::kept::hands::hand_named;
use crate::plugins::kept::why::told;
use crate::session::{Aside, Reads};
use crate::wiring::agents::Homes;
use crate::{Session, held};

mod strangers;
mod weighed;

use strangers::{Names, Stranger, strangers};
use weighed::{Ended, went_wrong};

const READ: &str = "activity.read";
const TASKS: &str = "tasks.read";
const JOURNAL: &str = "tasks.journal";
const HISTORY: &str = "history.read";
const DISTROS: &str = "platform.wsl";

const DAYS_BACK: i64 = 30;
const KINDS: [Maker; 4] = [Maker::Person, Maker::Agent, Maker::Plugin, Maker::Outside];

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    use tauri::Manager;
    let session = asked.app.state::<Mutex<Session>>();
    caught_up(&session)?;
    let homes = Homes::here();
    let looked = Looked {
        session: &session,
        record: asked.record,
        stopped: asked.stopped,
        here: &here(),
        homes: homes.as_ref(),
        now: Timestamp::now(),
        zone: TimeZone::system(),
        seen: Seen::default(),
    };
    Ok(tisty_plugin::calls::json(&looked.told(read(asked.args)?)?)?)
}

struct Looked<'a> {
    session: &'a Mutex<Session>,
    record: &'a Installed,
    stopped: &'a dyn Fn() -> bool,
    here: &'a str,
    homes: Option<&'a Homes>,
    now: Timestamp,
    zone: TimeZone,
    seen: Seen,
}

/// What every thing of one call is told from, each read once and only if one of them needs it.
#[derive(Default)]
struct Seen {
    whole: OnceCell<Whole>,
    hooks: OnceCell<Hooks>,
    /// By from when they count, or `None` for the mark of the person.
    meters: RefCell<BTreeMap<Option<Timestamp>, Rc<Vec<HookMeter>>>>,
    skills: OnceCell<Skills>,
    scripts: OnceCell<Calls>,
    strangers: OnceCell<Vec<Stranger>>,
}

/// All that was written, and how it stands.
struct Whole {
    log: Vec<Event>,
    state: Arc<State>,
    paths: Paths,
}

struct Hooks {
    /// The name the calls of each are kept under and its document, first the one those are told of.
    files: Vec<(String, String)>,
    /// Each name a yes lets run here or in a distro, and the document it was given to.
    yes: Vec<(String, String)>,
    calls: Calls,
    marks: Marks,
}

/// The time asked for, up to `until` and without it.
struct Window {
    from: Timestamp,
    until: Timestamp,
    first: Date,
    last: Date,
    zone: TimeZone,
    /// Whether it said from when, which goes before the mark the person put.
    says_from: bool,
    /// From when the plugin wants the runs counted, instead of from that mark.
    counts: Option<Timestamp>,
    /// How many of what happened to each thing are told one by one.
    latest: usize,
}

impl Window {
    fn day_of(&self, at: Timestamp) -> Date {
        at.to_zoned_datetime(self.zone.clone()).date()
    }

    fn holds(&self, at: Timestamp) -> bool {
        (self.from..self.until).contains(&at)
    }

    fn many(&self) -> i64 {
        self.first.duration_until(self.last).as_hours() / 24 + 1
    }

    fn days(&self) -> impl Iterator<Item = Date> {
        self.first
            .series(1.day())
            .take_while(|day| *day <= self.last)
    }
}

/// One thing that happened, and whether it did not end well. A month may hold half a million, so it is put into words only if it is told.
struct Fact<'a> {
    at: Timestamp,
    kind: DeedKind,
    by: Hand<'a>,
    version: Option<String>,
    run: Option<Run<'a>>,
    failed: bool,
}

#[derive(Clone)]
enum Hand<'a> {
    Of(MadeBy),
    /// An agent, by the word it calls itself.
    Agent(&'a str),
    Outside,
}

/// What one kind of thing has to tell. What it says nothing of stays empty, and what is not known stays `None`.
#[derive(Default)]
struct Facts<'a> {
    all: Vec<Fact<'a>>,
    /// Since when its changes are known, and its reads and its runs.
    changed: Option<Timestamp>,
    read: Option<Timestamp>,
    ran: Option<Timestamp>,
    /// Whether every run says if it stopped what called it.
    stops: bool,
    /// When it took another name: how much it was read that day is not known.
    turned: Vec<Timestamp>,
    unseen: Vec<String>,
    words: BTreeMap<Date, u32>,
    now: Vec<MadeBy>,
    notes: Vec<ActivityNote>,
    score: Option<u8>,
    parts: Vec<ScorePart>,
    versions: Vec<RunVersion>,
}

/// Whether the calls of a name are of one document alone.
enum Alone {
    Always,
    Since(Timestamp),
    /// Something out of reach has that name, or may have it.
    Not,
}

/// A document as it stands and the writes of it that are told.
struct Doc<'a> {
    kept: &'a Kept,
    /// `None` where it cannot be read now.
    says: Option<&'a str>,
    prints: &'a BTreeSet<String>,
    writes: &'a [history::Logged],
    since: Option<Timestamp>,
    /// How its history names its versions, or `None` where the plugin may not read it or what it says now.
    past: Option<past::Doc>,
}

impl Doc<'_> {
    /// Its history tells neither who made nor when each of those it covers something of.
    fn left(&self, print: &str) -> Option<String> {
        let called = self.past.as_ref()?.called(print, self.says?)?;
        (!called.hides).then_some(called.version)
    }

    /// The version whose name starts so, by the name its history has for it.
    fn ran(&self, short: &str) -> Option<String> {
        let (past, now) = (self.past.as_ref()?, self.says?);
        let mut prints = self.writes.iter().map(|one| &one.print);
        let print = prints.find(|one| hook_runs::version_of(one).as_deref() == Some(short))?;
        // What it says now is kept nowhere apart, and is a version all the same.
        let called = match *print == print_of_text(now) {
            true => past.called_now(now),
            false => past.called(print, now)?,
        };
        Some(called.version)
    }
}

impl Looked<'_> {
    fn told(&self, asked: ActivityGet) -> Result<Activities, Fault> {
        let window = self.window(&asked)?;
        let things: Vec<Thing> = asked.of.into_iter().collect();
        let many = i64::try_from(things.len()).unwrap_or(i64::MAX);
        if many.saturating_mul(window.many()) > MOST_DAYS_IN_ALL {
            return Err(Refused::TooBig.into());
        }
        let mut items = Vec::new();
        let mut lacking = Vec::new();
        for of in things {
            self.going()?;
            let activity = match self.of_one(&of, &window) {
                Ok(facts) => {
                    let mut said = laid_out(facts, &window, self.now);
                    if !holds(self.record, DISTROS) {
                        said.places.clear();
                    }
                    Some(said)
                }
                Err(fault) if fault.why == Refused::Missing => None,
                Err(fault) if fault.why == Refused::Denied => {
                    lacking.push(fault);
                    None
                }
                Err(fault) => return Err(fault),
            };
            items.push(ActivityItem { of, activity });
        }
        if items.is_empty() {
            return Err(Fault::invalid("of"));
        }
        if lacking.len() == items.len() {
            return Err(lacking.swap_remove(0));
        }
        Ok(Activities { items })
    }

    fn of_one(&self, of: &Thing, window: &Window) -> Result<Facts<'_>, Fault> {
        match of {
            Thing::Doc {
                doc,
                entry: None,
                version: None,
            } => self.of_a_doc(doc.as_str(), window),
            Thing::Task { task } => self.of_a_task(task.0, window),
            Thing::Script { script } => self.of_a_script(script.as_str(), window),
            _ => Err(Refused::Unfit.into()),
        }
    }

    fn window(&self, asked: &ActivityGet) -> Result<Window, Fault> {
        let at = |then: DateTime, named| {
            then.to_zoned_datetime(self.zone.clone())
                .map(|one| one.timestamp())
                .map_err(|_| Fault::invalid(named))
        };
        let start = |day, named| match day {
            Day::Whole(day) => at(day.into(), named),
            Day::At(then) => at(then, named),
        };
        let day_of = |at: Timestamp| at.to_zoned_datetime(self.zone.clone()).date();
        let to = asked.to.0.unwrap_or(Day::Whole(day_of(self.now)));
        let until = match to {
            Day::Whole(day) => {
                let next = day.tomorrow().map_err(|_| Fault::invalid("to"))?;
                at(next.into(), "to")?
            }
            Day::At(then) => at(then, "to")?,
        };
        let last = day_of(until.checked_sub(1.nanosecond()).unwrap_or(until));
        let from = match asked.from.0 {
            Some(day) => start(day, "from")?,
            None => {
                let day = last.checked_sub(DAYS_BACK.days());
                at(day.map_err(|_| Fault::invalid("to"))?.into(), "to")?
            }
        };
        if from >= until {
            return Err(Fault::invalid("from"));
        }
        let counts = asked.count_from.0.map(|day| start(day, "countFrom"));
        let first = day_of(from);
        let window = Window {
            from,
            until,
            first,
            last,
            zone: self.zone.clone(),
            says_from: asked.from.0.is_some(),
            counts: counts.transpose()?.map(|at| at.min(self.now)),
            latest: match asked.of.iter().count() > FEW_THINGS {
                true => FEWER_LATEST,
                false => MOST_LATEST,
            },
        };
        match window.many() > MOST_DAYS {
            true => Err(Refused::TooBig.into()),
            false => Ok(window),
        }
    }

    fn whole(&self) -> Result<&Whole, Fault> {
        if let Some(whole) = self.seen.whole.get() {
            return Ok(whole);
        }
        let (log, (state, paths)) =
            unheld_log(self.session, |now| (now.state.clone(), now.paths.clone())).map_err(told)?;
        Ok(self.seen.whole.get_or_init(|| Whole { log, state, paths }))
    }

    fn hooks(&self) -> &Hooks {
        self.seen.hooks.get_or_init(|| {
            let seen = Aside::of(&held(self.session));
            let cache = seen.paths().cache();
            let here = |card: &Card| kept_here(card, seen.device());
            Hooks {
                yes: user_hooks::hook_yeses(&seen),
                files: user_hooks::hook_files_of(&seen, here),
                calls: hook_runs::read_calls(cache, self.month()),
                marks: hook_meter::marks(cache, self.now),
            }
        })
    }

    fn meters(&self, from: Option<Timestamp>) -> Rc<Vec<HookMeter>> {
        let mut seen = self.seen.meters.borrow_mut();
        let meters = seen
            .entry(from)
            .or_insert_with(|| Rc::new(user_hooks::hook_meters(self.session, Period::Month, from)));
        Rc::clone(meters)
    }

    fn skills(&self) -> &Skills {
        self.seen
            .skills
            .get_or_init(|| skill_meter::skills(self.session, self.here, self.homes, self.now))
    }

    fn going(&self) -> Result<(), Fault> {
        match (self.stopped)() {
            true => Err(Refused::Cancelled.into()),
            false => Ok(()),
        }
    }

    fn of_a_doc(&self, id: &str, window: &Window) -> Result<Facts<'_>, Fault> {
        if !holds(self.record, DOCS) && !holds(self.record, PRIVATE) {
            return Err(lacks::of(self.record, DOCS).into());
        }
        let Whole { log, state, paths } = self.whole()?;
        let kept = doc_named(state, id)
            .filter(|kept| self.reaches_doc(state, kept))
            .ok_or(Refused::Missing)?;
        let since = doc_since(log, self.record, kept);
        let coming = || still_coming(self.session, &kept.file);
        // One not here yet, or that another program holds, still has what the log tells of it.
        let says = match tisty_session::reading::doc(&paths.docs(), &kept.file, coming) {
            Ok(says) => Some(says),
            Err(refused) => match told(refused) {
                fault if fault.why == Refused::Missing => return Err(fault),
                _ => None,
            },
        };
        let mut writes = history::logged(log, kept.id);
        let named = writes.iter().map(|one| one.print.clone());
        let prints = named.chain(says.as_deref().map(print_of_text)).collect();
        writes.retain(|one| told_from(since, one.wrote));
        // Where the names cannot be made, all the rest is told without them.
        let past = match self.reads_history(kept)? {
            true => {
                let now = held(self.session);
                let reaches =
                    |kept: &Kept, one: &str| doc_reached_by(&now.state, self.record, kept, one);
                past::Doc::of(&now, (&self.record.id, &reaches), kept, HISTORY).ok()
            }
            false => None,
        };
        let doc = Doc {
            kept,
            says: says.as_deref(),
            prints: &prints,
            writes: &writes,
            since,
            past,
        };
        let mut facts = self.written(&doc, window)?;
        let me = held(self.session).config.device_id.clone();
        let card = says.as_deref().and_then(Card::of);
        let card = card.filter(|card| agents::holds(state, kept) && kept_here(card, &me));
        if let Some(card) = card {
            self.going()?;
            match card.trigger {
                Some(_) => self.hooked(&doc, window, &mut facts)?,
                None if card.kind == Kind::Skill => self.called(&doc, &mut facts)?,
                None => {}
            }
        }
        Ok(facts)
    }

    fn reaches_doc(&self, state: &State, kept: &Kept) -> bool {
        [DOCS, READ]
            .iter()
            .all(|one| doc_within(state, self.record, kept, one))
    }

    /// Whether everything a name may stand for is within reach: otherwise a document of the same name would tell of another.
    fn reaches_all<'f>(&self, mut files: impl Iterator<Item = &'f String>) -> Result<bool, Fault> {
        let state = &self.whole()?.state;
        Ok(files
            .all(|file| doc_named(state, file).is_some_and(|kept| self.reaches_doc(state, kept))))
    }

    /// Since when nothing out of reach may have had the name of a document: a call says what it was called and not of which document.
    /// It counts from the day after, as the moment itself would tell what became of the other.
    fn alone(&self, own: DocId, has: impl Fn(&Names) -> bool) -> Result<Alone, Fault> {
        let whole = self.whole()?;
        let strangers = self.seen.strangers.get_or_init(|| {
            let me = held(self.session).config.device_id.clone();
            strangers(whole, self.record, &me, self.month())
        });
        let same = strangers
            .iter()
            .filter(|one| one.id != own && one.names.as_ref().is_none_or(&has));
        let mut last = None;
        for one in same {
            let Some(until) = one.until else {
                return Ok(Alone::Not);
            };
            last = last.max(Some(until));
        }
        let Some(last) = last else {
            return Ok(Alone::Always);
        };
        Ok(match next_day(&self.zone, last) {
            next if next <= self.now => Alone::Since(next),
            _ => Alone::Not,
        })
    }

    /// What a version said, while its text is kept.
    fn text_of(&self, kept: &Kept, print: &str) -> Option<String> {
        let paths = &self.seen.whole.get()?.paths;
        String::from_utf8(named::read(paths.data(), &kept.file, print)?).ok()
    }

    fn reads_history(&self, kept: &Kept) -> Result<bool, Fault> {
        let held = holds(self.record, HISTORY);
        Ok(held && doc_within(&self.whole()?.state, self.record, kept, HISTORY))
    }

    fn written(&self, doc: &Doc<'_>, window: &Window) -> Result<Facts<'_>, Fault> {
        let Doc {
            kept,
            says,
            writes,
            since,
            ..
        } = *doc;
        let state = &self.whole()?.state;
        let print = says.map(print_of_text);
        let mut counted: BTreeMap<&str, Option<u32>> = BTreeMap::new();
        if let (Some(print), Some(says)) = (&print, says) {
            counted.insert(print, Some(words_in(says)));
        }
        let today = window.day_of(self.now);
        let mut words = BTreeMap::new();
        let mut last: Option<&history::Logged> = None;
        let mut left = writes.iter().peekable();
        for day in window.days().take_while(|day| *day <= today) {
            while let Some(one) = left.next_if(|one| window.day_of(one.wrote) <= day) {
                last = Some(one);
            }
            // What it says now is what it can read, whoever wrote it and whether the log names it yet.
            let standing = match day == today && since.is_some() {
                true => print.as_deref(),
                false => last.map(|one| one.print.as_str()),
            };
            let Some(stood) = standing else {
                continue;
            };
            if !counted.contains_key(stood) {
                self.going()?;
            }
            let many = counted
                .entry(stood)
                .or_insert_with(|| self.text_of(kept, stood).map(|text| words_in(&text)));
            if let Some(many) = many {
                words.insert(day, *many);
            }
        }
        let all = writes
            .iter()
            .filter(|one| window.holds(one.wrote))
            .rev()
            .enumerate()
            .map(|(before, one)| {
                let by = match one.signed {
                    Some(_) => outside(),
                    None => self.made_by(state, Some(&one.device), one.via.as_deref()),
                };
                let version = match before < window.latest {
                    true => {
                        self.going()?;
                        doc.left(&one.print)
                    }
                    false => None,
                };
                Ok(Fact {
                    version,
                    ..Fact::of(one.wrote, DeedKind::Changed, Hand::Of(by))
                })
            })
            .collect::<Result<_, Fault>>()?;
        Ok(Facts {
            all,
            changed: since,
            words,
            ..Facts::default()
        })
    }

    // Another plugin did it, and which one is nobody else's.
    fn made_by(&self, state: &State, by: Option<&DeviceId>, via: Option<&str>) -> MadeBy {
        let agent = by.is_some_and(|one| state.assistants.contains(one));
        match via {
            Some(via) if from_a_plugin(via) => {
                let id = hand_named(via);
                MadeBy {
                    kind: Maker::Plugin,
                    name: (id == self.record.id).then_some(id),
                }
            }
            _ if agent => MadeBy {
                kind: Maker::Agent,
                name: via.map(hand_named),
            },
            _ => person(),
        }
    }

    fn called(&self, doc: &Doc<'_>, facts: &mut Facts<'_>) -> Result<(), Fault> {
        let Some(called) = self.skills().of(&doc.kept.file) else {
            return Ok(());
        };
        facts.unseen = called.unseen;
        let Some(runs) = called.runs else {
            return Ok(());
        };
        if !self.reaches_all(called.docs.iter())? {
            return Ok(());
        }
        let Whole { log, paths, .. } = self.whole()?;
        let told = Told {
            log,
            paths,
            me: &held(self.session).config.device_id.clone(),
            zone: &self.zone,
            month: self.month(),
            now: self.now,
        };
        let Some(borne) = doc.says.and_then(|says| borne(&told, doc.kept, says)) else {
            return Ok(());
        };
        let has = |names: &Names| borne.names().any(|one| names.skills.contains(one));
        let alone = self.alone(doc.kept.id, has)?;
        let alone = match alone {
            Alone::Not => return Ok(()),
            Alone::Since(at) => Some(at),
            Alone::Always => None,
        };
        let since = doc.since.map(|since| since.max(self.month()));
        let since = since.max(alone).max(Some(borne.known));
        let Some(since) = since.filter(|since| doc.since.is_some() && *since <= self.now) else {
            return Ok(());
        };
        let runs = runs
            .iter()
            .filter(|run| run.at >= since && borne.had(&run.skill, run.at));
        facts.all.extend(runs.map(read_by));
        facts.read = Some(since);
        facts.turned = borne.turned;
        Ok(())
    }

    fn hooked<'a>(
        &'a self,
        doc: &Doc<'_>,
        window: &Window,
        facts: &mut Facts<'a>,
    ) -> Result<(), Fault> {
        let Hooks {
            files,
            yes,
            calls,
            marks,
        } = self.hooks();
        let file = &doc.kept.file;
        let Some((name, _)) = files.iter().find(|(_, one)| one == file) else {
            return Ok(());
        };
        let sharing = || {
            let same = files.iter().filter(|(one, _)| one == name);
            same.map(|(_, file)| file)
        };
        // Its calls are told of the first of its name alone.
        if sharing().next() != Some(file) || !self.reaches_all(sharing())? {
            return Ok(());
        }
        // The agents go on calling what was let run under that name until it is taken from them.
        let state = &self.whole()?.state;
        let ours = |other: &String| {
            let kept = doc_named(state, other);
            other == file || kept.is_some_and(|kept| self.reaches_doc(state, kept))
        };
        if !yes
            .iter()
            .filter(|(one, _)| one == name)
            .all(|(_, other)| ours(other))
        {
            return Ok(());
        }
        let alone = match self.alone(doc.kept.id, |names| names.hooks.contains(name))? {
            Alone::Not => return Ok(()),
            Alone::Since(at) => Some(at),
            Alone::Always => None,
        };
        let mark = marks.get(name).copied();
        let month = Some(self.month());
        let all: Vec<Run> = calls
            .iter()
            .filter(|run| run.hook() == name && told_from(month, run.at()))
            .collect();
        let since = doc.since.max(month).max(alone);
        let since = since.filter(|_| doc.since.is_some());
        let prints: BTreeSet<String> = doc
            .prints
            .iter()
            .filter_map(|print| hook_runs::version_of(print))
            .collect();
        // Where another had its name, a call that says the print it ran under says too whether it was this one.
        let of_it =
            |run: &Run| alone.is_none() || run.version().is_none_or(|one| prints.contains(one));
        let of_all = all.len();
        let (own, others): (Vec<Run>, Vec<Run>) = all
            .into_iter()
            .partition(|run| told_from(since, run.at()) && of_it(run));
        let counted = window
            .counts
            .map(|at| since.map_or(at, |since| since.max(at)));
        let begins = counted.or(mark);
        let marked = |run: &Run| begins.is_none_or(|begins| run.at() >= begins);
        // Weighed from a moment the plugin picks, it would find out by asking again and again when another one last ran.
        let whole = match counted {
            Some(_) => since.is_some() && !others.iter().any(|run| told_from(since, run.at())),
            None => own.len() == of_all || !others.iter().any(marked),
        };
        let mark = mark.filter(|_| !window.says_from);
        facts.ran = since.max(counted.or(mark)).filter(|_| since.is_some());
        facts.stops = true;
        let told = own.iter().filter(|run| told_from(facts.ran, run.at()));
        facts
            .all
            .extend(told.map(|run| ran(*run, Hand::Agent(run.agent()), amiss(run.outcome()))));
        let weighed: Vec<Run> = own.into_iter().filter(marked).collect();
        // What Tisty thinks of it weighs all of its calls, and some are not this document's to tell.
        let from = match others.is_empty() {
            true => window.counts,
            false => counted,
        };
        let meters = whole.then(|| self.meters(from));
        let meter = meters.iter().flat_map(|all| all.iter());
        let meter = meter
            .map(|one| &one.meter)
            .find(|meter| meter.hook == *name);
        let lang = self.lang();
        if let Some(meter) = meter {
            facts.notes = weighed::notes(lang, meter, &Ended::of_a_hook(meter));
        }
        let score = meter.and_then(|meter| meter.score.as_ref());
        if let (Some(meter), Some(score)) = (meter, score) {
            facts.score = score.grade;
            facts.parts = weighed::parts(lang, meter, score);
            facts.notes.extend(weighed::remarks(lang, score));
        }
        let name_of = |short: &str| self.going().map(|()| doc.ran(short));
        facts.versions = weighed::versions(&weighed, name_of, score)?;
        facts.versions.truncate(MOST_SHARES);
        Ok(())
    }

    fn lang(&self) -> &'static str {
        crate::native::lang(held(self.session).locale.as_deref())
    }

    fn month(&self) -> Timestamp {
        let month = jiff::SignedDuration::from_hours(24 * hook_meter::DAYS);
        self.now.checked_sub(month).unwrap_or(self.now)
    }

    fn of_a_script(&self, name: &str, window: &Window) -> Result<Facts<'_>, Fault> {
        // It is in no folder, so one held to a folder does not reach it.
        if !reaches(self.record, READ, Target::Task { list: None }) {
            return Err(Refused::Missing.into());
        }
        let paths = held(self.session).paths.clone();
        let id = &self.record.id;
        let approved = match scripts::kept(&paths.plugins(), id, name) {
            scripts::Kept::Absent => return Err(Refused::Missing.into()),
            scripts::Kept::Unread => None,
            scripts::Kept::Here(approval) => Some(approval),
        };
        let version = approved
            .as_ref()
            .and_then(|one| hook_runs::version_of(&one.print));
        let key = scripts::key(id, name);
        let calls = self.seen.scripts.get_or_init(|| {
            hook_runs::read_calls(&paths.cache().join(scripts::CALLS), self.month())
        });
        // Its lines are all the same script.
        let its = |run: &Run| {
            scripts::called(run.hook()).is_some_and(|(owner, of, _)| (owner, of) == (id, name))
        };
        let mut own: Vec<Run> = calls.iter().filter(its).collect();
        // A yes given again is not the first there was.
        let first = own.iter().map(|run| run.at());
        let first = first.chain(approved.map(|one| one.at)).min();
        own.retain(|run| window.counts.is_none_or(|counts| run.at() >= counts));
        let ended = Ended::of_a_script(&own);
        let meter = hook_meter::measured_as_one(&key, own.clone(), self.now, &self.zone);
        let lang = self.lang();
        let score = hook_meter::of_a_script(&own, version.as_deref(), &went_wrong, self.now);
        let (mut notes, mut parts) = (Vec::new(), Vec::new());
        if let Some(meter) = meter {
            notes = weighed::notes(lang, &meter, &ended);
            notes.extend(weighed::remarks(lang, &score));
            parts = weighed::parts_of_a_script(lang, &meter, &score);
        }
        Ok(Facts {
            notes,
            parts,
            score: score.grade,
            ran: first
                .map(|first| first.max(self.month()))
                .map(|first| window.counts.map_or(first, |counts| first.max(counts))),
            all: own
                .into_iter()
                .map(|run| ran(run, Hand::Outside, went_wrong(run)))
                .collect(),
            ..Facts::default()
        })
    }

    fn of_a_task(&self, id: TaskId, window: &Window) -> Result<Facts<'_>, Fault> {
        // What it lacks is said before a log that may be long is read.
        if !holds(self.record, TASKS) {
            return Err(lacks::of(self.record, TASKS).into());
        }
        let Whole { log, state, paths } = self.whole()?;
        let task = task_read(state, self.record, id)?;
        if !self.reaches_list(READ, task) {
            return Err(Refused::Missing.into());
        }
        let since = reached_since(log, &[id].into(), |then| {
            then.tasks.get(&id).map(|one| self.reaches_list(TASKS, one))
        });
        let journal = self.reaches_list(JOURNAL, task);
        let pages: Vec<Page> = story(log, id)
            .pages
            .into_iter()
            .filter(|page| told_from(since, page.at))
            .filter(|page| match about(&page.chapter) {
                About::Task => true,
                About::Journal => journal,
                About::Other(other) => task_read(state, self.record, other).is_ok(),
                About::Unsaid => false,
            })
            .collect();
        let by = |page: &Page| self.made_by(state, Some(&page.by), page.via.as_deref());
        Ok(Facts {
            all: pages
                .iter()
                .filter(|page| window.holds(page.at))
                .map(|page| Fact::of(page.at, DeedKind::Changed, Hand::Of(by(page))))
                .collect(),
            changed: since,
            now: self.at_it(paths, &pages, id, by),
            ..Facts::default()
        })
    }

    fn reaches_list(&self, permission: &str, task: &Task) -> bool {
        let list = list_of(task);
        let list = list.as_deref();
        reaches(self.record, permission, Target::Task { list })
    }

    /// Who leads says only its seat, so it is named when a single agent has written since it took it.
    fn at_it(
        &self,
        paths: &Paths,
        pages: &[Page],
        id: TaskId,
        by: impl Fn(&Page) -> MadeBy,
    ) -> Vec<MadeBy> {
        let standing = seats::standing_here(paths, &id.to_string(), self.now);
        let Some(lead) = standing.filter(|one| one.leading) else {
            return Vec::new();
        };
        let lately = jiff::SignedDuration::from_mins(1);
        let from = lead.at.checked_sub(lately).unwrap_or(lead.at);
        let names: BTreeSet<Option<String>> = pages
            .iter()
            .filter(|page| page.at >= from)
            .map(by)
            .filter(|one| one.kind == Maker::Agent)
            .map(|one| one.name)
            .collect();
        let name = match names.len() {
            1 => names.into_iter().next().flatten(),
            _ => None,
        };
        vec![MadeBy {
            kind: Maker::Agent,
            name,
        }]
    }
}

impl<'a> Fact<'a> {
    fn of(at: Timestamp, kind: DeedKind, by: Hand<'a>) -> Self {
        Self {
            at,
            kind,
            by,
            version: None,
            run: None,
            failed: false,
        }
    }

    fn took(&self) -> Option<u64> {
        self.run.and_then(hook_meter::took)
    }

    /// A script says it only where its author wrote what to answer: by its code alone nobody knows.
    fn stopped(&self) -> Option<bool> {
        let run = self.run?;
        match self.by {
            Hand::Agent(_) => Some(hook_meter::acted(run)),
            _ => run.acted(),
        }
    }

    fn deed(&self) -> Deed {
        Deed {
            kind: self.kind,
            at: self.at.to_string(),
            by: self.by.named(),
            version: self.version.clone(),
            ended: self.run.map(|run| weighed::end_of(run.outcome())),
            code: self.run.and_then(Run::code),
            took_ms: self.took(),
            about: self.run.and_then(Run::tool).map(str::to_owned),
            stopped: self.stopped(),
        }
    }
}

impl Hand<'_> {
    fn named(&self) -> MadeBy {
        match self {
            Self::Of(by) => by.clone(),
            Self::Agent(word) => MadeBy {
                kind: Maker::Agent,
                name: Some(hand_named(word)),
            },
            Self::Outside => outside(),
        }
    }

    /// The same for every deed of one hand.
    fn key(&self) -> (Option<usize>, Option<&str>) {
        let at = |kind| KINDS.iter().position(|one| *one == kind);
        match self {
            Self::Of(by) => (at(by.kind), by.name.as_deref()),
            Self::Agent(word) => (at(Maker::Agent), Some(word)),
            Self::Outside => (at(Maker::Outside), None),
        }
    }
}

/// One kept for another computer neither runs nor is read on this one.
fn kept_here(card: &Card, me: &DeviceId) -> bool {
    card.computer.as_ref().is_none_or(|one| one == me)
}

fn told_from(since: Option<Timestamp>, at: Timestamp) -> bool {
    since.is_some_and(|since| at >= since)
}

fn person() -> MadeBy {
    MadeBy {
        kind: Maker::Person,
        name: None,
    }
}

fn outside() -> MadeBy {
    MadeBy {
        kind: Maker::Outside,
        name: None,
    }
}

fn ran<'a>(run: Run<'a>, by: Hand<'a>, failed: bool) -> Fact<'a> {
    Fact {
        run: Some(run),
        failed,
        ..Fact::of(run.at(), DeedKind::Ran, by)
    }
}

fn read_by<'a>(run: &SkillRun) -> Fact<'a> {
    let by = match run.by {
        By::Person => person(),
        By::Agent => MadeBy {
            kind: Maker::Agent,
            name: Some(hand_named(&run.agent)),
        },
    };
    Fact::of(run.at, DeedKind::Read, Hand::Of(by))
}

fn words_in(text: &str) -> u32 {
    let own = tisty_markdown::front::span(text).map_or(0, |at| at.end);
    u32::try_from(text[own..].split_whitespace().count()).unwrap_or(u32::MAX)
}

fn doc_since(log: &[Event], record: &Installed, kept: &Kept) -> Option<Timestamp> {
    let above = kept.hung_from.iter().chain(&kept.page_of);
    let ids: BTreeSet<DocId> = above.copied().chain([kept.id]).collect();
    let mut since = None;
    as_they_went(log, &ids, |event, then| {
        let Some(was) = then.docs.get(&kept.id) else {
            return;
        };
        let within = |one| doc_judged(then, record, was, one, false);
        since = match within(DOCS) && within(READ) {
            true => since.or(Some(event.timestamp)),
            false => None,
        };
    });
    since
}

/// What a chapter of a task's story tells of, as far as what it takes to read it.
enum About {
    Task,
    Journal,
    Other(TaskId),
    /// Something no call tells a plugin.
    Unsaid,
}

fn about(chapter: &Chapter) -> About {
    match chapter {
        Chapter::Born { .. }
        | Chapter::Retitled { .. }
        | Chapter::Dated { .. }
        | Chapter::Bounded { .. }
        | Chapter::Placed { .. }
        | Chapter::Filed { .. }
        | Chapter::Tagged { .. }
        | Chapter::Cadenced { .. }
        | Chapter::Described { .. }
        | Chapter::Planned { .. }
        | Chapter::Ticked { .. }
        | Chapter::Unticked { .. }
        | Chapter::Reworded { .. }
        | Chapter::Unplanned { .. }
        | Chapter::StepDropped { .. }
        | Chapter::StepUndropped { .. }
        | Chapter::Said { .. }
        | Chapter::Unsaid { .. }
        | Chapter::SectionAdded { .. }
        | Chapter::SectionRenamed { .. }
        | Chapter::SectionRemoved { .. }
        | Chapter::SectionWritten { .. }
        | Chapter::StepWritten { .. }
        | Chapter::Closed
        | Chapter::Dropped
        | Chapter::Reopened
        | Chapter::HandedToPerson
        | Chapter::HandedToAgent
        | Chapter::SaidDone
        | Chapter::SaidNotDoing
        | Chapter::Withdrew { .. } => About::Task,
        Chapter::Wrote { .. }
        | Chapter::Rewrote { .. }
        | Chapter::Recorded { .. }
        | Chapter::Unrecorded { .. }
        | Chapter::Restaged { .. }
        | Chapter::Marked { .. } => About::Journal,
        Chapter::Joined { whole, .. } | Chapter::Loosened { whole, .. } => About::Other(*whole),
        Chapter::PartJoined { part, .. } | Chapter::PartLoosened { part, .. } => {
            About::Other(*part)
        }
        Chapter::Referred { .. }
        | Chapter::Unreferred { .. }
        | Chapter::Rereferred { .. }
        | Chapter::ReopenAsked
        | Chapter::LeftClosed
        | Chapter::OwnerAsked
        | Chapter::KeptMine
        | Chapter::Converted { .. }
        | Chapter::Opened
        | Chapter::Shut => About::Unsaid,
    }
}

/// What those with the same key add up to, the most first.
fn shared<'f, K: Ord>(
    all: &'f [Fact<'_>],
    key: impl Fn(&'f Fact<'_>) -> Option<K>,
    named: impl Fn(&'f Fact<'_>) -> (Option<String>, Option<Maker>),
) -> Vec<ActivityShare> {
    struct Sum<'f, 'a> {
        one: &'f Fact<'a>,
        times: u32,
        stopped: Option<u32>,
        took_ms: u64,
    }
    let mut by: BTreeMap<K, Sum<'f, '_>> = BTreeMap::new();
    for one in all {
        let Some(key) = key(one) else {
            continue;
        };
        let sum = by.entry(key).or_insert(Sum {
            one,
            times: 0,
            stopped: None,
            took_ms: 0,
        });
        sum.times += 1;
        if let Some(stopped) = one.stopped() {
            *sum.stopped.get_or_insert(0) += u32::from(stopped);
        }
        sum.took_ms = sum.took_ms.saturating_add(one.took().unwrap_or(0));
    }
    let mut by: Vec<Sum<'f, '_>> = by.into_values().collect();
    by.sort_by_key(|sum| std::cmp::Reverse(sum.times));
    by.into_iter()
        .take(MOST_SHARES)
        .map(|sum| {
            let (name, kind) = named(sum.one);
            ActivityShare {
                name,
                kind,
                times: sum.times,
                stopped: sum.stopped,
                took_ms: sum.took_ms,
            }
        })
        .collect()
}

fn slowest(all: &[Fact<'_>]) -> Vec<Deed> {
    let mut timed: Vec<&Fact> = all.iter().filter(|one| one.took().is_some()).collect();
    timed.sort_by_key(|one| std::cmp::Reverse(one.took()));
    let slowest = timed.into_iter().take(MOST_SLOWEST);
    slowest.map(Fact::deed).collect()
}

/// How long they usually take and how long the slow ones do.
fn speed(all: &[Fact<'_>], window: &Window, now: Timestamp) -> (Option<u64>, Option<u64>) {
    let runs = all.iter().filter_map(|one| one.run).collect();
    let meter = hook_meter::measured_as_one("", runs, now, &window.zone);
    meter.map_or((None, None), |meter| {
        (meter.times.typical_ms, meter.times.slow_ms)
    })
}

fn ends(all: &[Fact<'_>]) -> Vec<EndShare> {
    let mut by: BTreeMap<RunEnd, u32> = BTreeMap::new();
    for run in all.iter().filter_map(|one| one.run) {
        *by.entry(weighed::end_of(run.outcome())).or_default() += 1;
    }
    by.into_iter()
        .map(|(ended, times)| EndShare { ended, times })
        .collect()
}

fn laid_out(mut facts: Facts<'_>, window: &Window, now: Timestamp) -> Activity {
    facts.all.retain(|one| window.holds(one.at));
    facts.all.sort_by_key(|one| std::cmp::Reverse(one.at));
    let today = window.day_of(now);
    let known = |since: Option<Timestamp>, day: Date| {
        let first = window.day_of(since?);
        (first..=today).contains(&day).then_some(0)
    };
    let mut days: BTreeMap<Date, ActivityDay> = window
        .days()
        .map(|day| {
            let empty = ActivityDay {
                day: day.to_string(),
                changes: known(facts.changed, day),
                reads: known(facts.read, day),
                runs: known(facts.ran, day),
                failed: known(facts.ran, day),
                stopped: known(facts.ran, day).filter(|_| facts.stops),
                took_ms: known(facts.ran, day).map(u64::from),
                words: facts.words.get(&day).copied(),
            };
            (day, empty)
        })
        .collect();
    let add = |many: &mut Option<u32>| *many = Some(many.unwrap_or(0) + 1);
    for one in &facts.all {
        let Some(day) = days.get_mut(&window.day_of(one.at)) else {
            continue;
        };
        add(match one.kind {
            DeedKind::Changed => &mut day.changes,
            DeedKind::Read => &mut day.reads,
            DeedKind::Ran => &mut day.runs,
        });
        if one.failed {
            add(&mut day.failed);
        }
        if let Some(stopped) = one.stopped() {
            *day.stopped.get_or_insert(0) += u32::from(stopped);
        }
        if let Some(took) = one.took() {
            day.took_ms = Some(day.took_ms.unwrap_or(0).saturating_add(took));
        }
    }
    for at in &facts.turned {
        if let Some(day) = days.get_mut(&window.day_of(*at)) {
            day.reads = None;
        }
    }
    let who = shared(
        &facts.all,
        |one| (one.kind != DeedKind::Changed).then(|| one.by.key()),
        |one| {
            let by = one.by.named();
            (by.name, Some(by.kind))
        },
    );
    let about = shared(
        &facts.all,
        |one| one.run.map(Run::tool),
        |one| (one.run.and_then(Run::tool).map(str::to_owned), None),
    );
    let places = shared(
        &facts.all,
        |one| one.run.map(Run::distro),
        |one| {
            let id = one.run.and_then(Run::distro);
            let named = |id: &str| crate::wiring::distro_named(id).unwrap_or_else(|| id.to_owned());
            (id.map(named), None)
        },
    );
    let (slowest, ends) = (slowest(&facts.all), ends(&facts.all));
    let (typical_ms, slow_ms) = speed(&facts.all, window, now);
    Activity {
        since: facts.ran.or(facts.read).map(|at| at.to_string()),
        unseen: facts.unseen,
        days: days.into_values().collect(),
        latest: facts
            .all
            .iter()
            .take(window.latest)
            .map(Fact::deed)
            .collect(),
        slowest,
        typical_ms,
        slow_ms,
        ends,
        who,
        about,
        places,
        now: facts.now,
        notes: facts.notes,
        score: facts.score,
        parts: facts.parts,
        versions: facts.versions,
    }
}

#[cfg(test)]
#[path = "activity_test.rs"]
mod tests;
