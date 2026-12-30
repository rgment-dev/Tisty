use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use serde_json::Value;
use tisty_core::api::documents::docs::print_of_text;
use tisty_core::api::documents::history::{self, named};
use tisty_core::api::documents::reached_since::reached_since;
use tisty_core::api::mcp::agent::from_a_plugin;
use tisty_core::api::mcp::hook_meter::{self, Meter, Period, amiss};
use tisty_core::api::mcp::hook_runs::{self, Call as Run, Outcome};
use tisty_core::api::mcp::skill_runs::{By, SkillRun};
use tisty_core::api::programs::scripts;
use tisty_core::api::syncing::agents::{self, Card, Kind};
use tisty_core::api::tasks::seats;
use tisty_core::api::tasks::story::{Chapter, Page, story};
use tisty_core::event::DeviceId;
use tisty_core::i18n;
use tisty_core::model::{DocId, Kept, Task, TaskId};
use tisty_core::{Event, Paths, State};
use tisty_plugin::bridge::{PRIVATE, READ as DOCS, Target, holds, reaches};
use tisty_plugin::calls::activity::{
    Activity, ActivityDay, ActivityGet, ActivityNote, Deed, DeedKind, MOST_DAYS, MOST_LATEST,
    NoteTone,
};
use tisty_plugin::calls::things::{MadeBy, Maker, Thing};
use tisty_plugin::calls::{Fault, Refused, read};
use tisty_plugin::record::Installed;

use super::Asked;
use crate::answers::agents_sync::here;
use crate::answers::papers::still_coming;
use crate::answers::tasks::unheld_log;
use crate::answers::{skill_meter, user_hooks};
use crate::plugin_bridge::why::told;
use crate::plugin_bridge::{caught_up, doc_judged, doc_named, doc_within, lacks, list_of};
use crate::plugin_journal::{hand_named, task_read};
use crate::session::Aside;
use crate::{Session, held};

const READ: &str = "activity.read";
const TASKS: &str = "tasks.read";
const JOURNAL: &str = "tasks.journal";
const HISTORY: &str = "history.read";

const DAYS_BACK: i64 = 30;
// One of each so many.
const OFTEN_AMISS: u32 = 50;
const NEAR_THE_LIMIT: f64 = 0.8;

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    use tauri::Manager;
    let session = asked.app.state::<Mutex<Session>>();
    caught_up(&session)?;
    let looked = Looked {
        session: &session,
        record: asked.record,
        stopped: asked.stopped,
        here: &here(),
        now: Timestamp::now(),
        zone: TimeZone::system(),
    };
    Ok(crate::plugin_bridge::json(
        &looked.told(read(asked.args)?)?,
    )?)
}

struct Looked<'a> {
    session: &'a Mutex<Session>,
    record: &'a Installed,
    stopped: &'a dyn Fn() -> bool,
    here: &'a str,
    now: Timestamp,
    zone: TimeZone,
}

/// The days asked for, the last one too.
struct Window {
    first: Date,
    last: Date,
    zone: TimeZone,
}

impl Window {
    fn day_of(&self, at: Timestamp) -> Date {
        at.to_zoned_datetime(self.zone.clone()).date()
    }

    fn holds(&self, at: Timestamp) -> bool {
        (self.first..=self.last).contains(&self.day_of(at))
    }

    fn days(&self) -> impl Iterator<Item = Date> {
        self.first
            .series(1.day())
            .take_while(|day| *day <= self.last)
    }
}

/// One thing that happened, and whether it did not end well.
struct Fact {
    at: Timestamp,
    deed: Deed,
    failed: bool,
}

/// What one kind of thing has to tell. What it says nothing of stays empty.
#[derive(Default)]
struct Facts {
    all: Vec<Fact>,
    words: BTreeMap<Date, u32>,
    now: Vec<MadeBy>,
    notes: Vec<ActivityNote>,
    score: Option<u8>,
}

/// A document as it stands and all that was written of it.
struct Doc<'a> {
    log: &'a [Event],
    state: &'a State,
    paths: &'a Paths,
    kept: &'a Kept,
    says: &'a str,
}

impl Looked<'_> {
    fn told(&self, asked: ActivityGet) -> Result<Activity, Fault> {
        let window = self.window(&asked)?;
        let facts = match &asked.of {
            Thing::Doc {
                doc,
                entry: None,
                version: None,
            } => self.of_a_doc(doc.as_str(), &window)?,
            Thing::Task { task } => self.of_a_task(task.0, &window)?,
            Thing::Script { script } => self.of_a_script(script.as_str())?,
            _ => return Err(Refused::Unfit.into()),
        };
        self.going()?;
        Ok(laid_out(asked.of, facts, &window))
    }

    fn window(&self, asked: &ActivityGet) -> Result<Window, Fault> {
        let today = self.now.to_zoned_datetime(self.zone.clone()).date();
        let last = asked.to.0.map_or(today, |day| day.0);
        let first = match asked.from.0 {
            Some(day) => day.0,
            None => last
                .checked_sub(DAYS_BACK.days())
                .map_err(|_| Fault::invalid("to"))?,
        };
        if first > last {
            return Err(Fault::invalid("from"));
        }
        let many = first.duration_until(last).as_hours() / 24 + 1;
        if many > MOST_DAYS {
            return Err(Refused::TooBig.into());
        }
        Ok(Window {
            first,
            last,
            zone: self.zone.clone(),
        })
    }

    fn going(&self) -> Result<(), Fault> {
        match (self.stopped)() {
            true => Err(Refused::Cancelled.into()),
            false => Ok(()),
        }
    }

    fn of_a_doc(&self, id: &str, window: &Window) -> Result<Facts, Fault> {
        if !holds(self.record, DOCS) && !holds(self.record, PRIVATE) {
            return Err(lacks::of(self.record, DOCS).into());
        }
        let (kept, of_agents) = {
            let now = held(self.session);
            let kept = doc_named(&now.state, id)
                .filter(|kept| self.reaches_doc(&now.state, kept))
                .ok_or(Refused::Missing)?;
            (kept.clone(), agents::holds(&now.state, kept))
        };
        self.going()?;
        let (log, (state, paths)) =
            unheld_log(self.session, |now| (now.state.clone(), now.paths.clone())).map_err(told)?;
        let since = doc_since(&log, self.record, &kept);
        let coming = || still_coming(self.session, &kept.file);
        let says = tisty_session::reading::doc(&paths.docs(), &kept.file, coming).map_err(told)?;
        let card = Card::of(&says);
        let doc = Doc {
            log: &log,
            state: &state,
            paths: &paths,
            kept: &kept,
            says: &says,
        };
        let mut facts = self.written(&doc, since, window)?;
        if let Some(card) = card.filter(|_| of_agents) {
            self.going()?;
            match card.trigger {
                Some(_) => self.hooked(&kept.file, since, &mut facts),
                None if card.kind == Kind::Skill => self.called(&kept.file, since, &mut facts),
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
    fn reaches_all(&self, files: &[String]) -> bool {
        let now = held(self.session);
        files.iter().all(|file| {
            doc_named(&now.state, file).is_some_and(|kept| self.reaches_doc(&now.state, kept))
        })
    }

    fn written(
        &self,
        doc: &Doc<'_>,
        since: Option<Timestamp>,
        window: &Window,
    ) -> Result<Facts, Fault> {
        let Doc {
            log,
            state,
            paths,
            kept,
            says,
        } = *doc;
        let writes: Vec<history::Logged> = history::logged(log, kept.id)
            .into_iter()
            .filter(|one| told_from(since, one.wrote))
            .collect();
        let versions = holds(self.record, HISTORY) && self.reads_history(state, kept);
        let print = print_of_text(says);
        let then = |print: &str| {
            let was = named::read(paths.data(), &kept.file, print)?;
            String::from_utf8(was).ok()
        };
        let mut counted: BTreeMap<&str, Option<u32>> = BTreeMap::new();
        counted.insert(&print, Some(words_in(says)));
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
                true => Some(print.as_str()),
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
                .or_insert_with(|| then(stood).map(|text| words_in(&text)));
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
                let shown = versions && before < MOST_LATEST;
                let version = (shown && then(&one.print).is_some()).then(|| one.print.clone());
                Fact::of(one.wrote, DeedKind::Changed, by, version)
            })
            .collect();
        Ok(Facts {
            all,
            words,
            ..Facts::default()
        })
    }

    fn reads_history(&self, state: &State, kept: &Kept) -> bool {
        doc_within(state, self.record, kept, HISTORY)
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

    fn called(&self, file: &str, since: Option<Timestamp>, facts: &mut Facts) {
        let Some(called) = skill_meter::called(self.session, self.here, file, self.now) else {
            return;
        };
        if !self.reaches_all(&called.docs) {
            return;
        }
        let runs = called.runs.iter().filter(|run| told_from(since, run.at));
        facts.all.extend(runs.map(read_by));
    }

    fn hooked(&self, file: &str, since: Option<Timestamp>, facts: &mut Facts) {
        let seen = Aside::of(&held(self.session));
        let sharing = user_hooks::sharing_a_name(&seen, file);
        if sharing.is_empty() || !self.reaches_all(&sharing) {
            return;
        }
        let meters = user_hooks::hook_meters(self.session, Period::Month);
        let Some(meter) = meters
            .into_iter()
            .find(|one| one.file.as_deref() == Some(file))
            .map(|one| one.meter)
        else {
            return;
        };
        let cache = crate::session::Reads::paths(&seen).cache().to_path_buf();
        let calls = hook_runs::read_calls(&cache, self.month());
        let marked = meter.marked_at;
        let all: Vec<Run> = calls
            .iter()
            .filter(|run| run.hook() == meter.hook)
            .filter(|run| marked.is_none_or(|mark| run.at() >= mark))
            .collect();
        let own = all.iter().filter(|run| told_from(since, run.at()));
        let whole = own.clone().count() == all.len();
        facts.all.extend(own.map(|run| {
            let by = MadeBy {
                kind: Maker::Agent,
                name: Some(hand_named(run.agent())),
            };
            ran(*run, by, amiss(run.outcome()))
        }));
        // What Tisty thinks of it weighs all of its calls, and some are not this document's to tell.
        if whole {
            let ended = Ended {
                of: meter.times.calls - meter.counts.not_allowed - meter.counts.turned_off,
                amiss: meter.times.unchecked,
                late: meter.counts.timed_out,
                code: None,
            };
            facts.notes = self.notes(&meter, &ended);
            facts.score = meter.score.and_then(|score| score.grade);
        }
    }

    fn month(&self) -> Timestamp {
        let month = jiff::SignedDuration::from_hours(24 * hook_meter::DAYS);
        self.now.checked_sub(month).unwrap_or(self.now)
    }

    fn of_a_script(&self, name: &str) -> Result<Facts, Fault> {
        // It is in no folder, so one held to a folder does not reach it.
        if !reaches(self.record, READ, Target::Task { list: None }) {
            return Err(Refused::Missing.into());
        }
        let paths = held(self.session).paths.clone();
        let id = &self.record.id;
        if scripts::kept(&paths.plugins(), id, name) == scripts::Kept::Absent {
            return Err(Refused::Missing.into());
        }
        let key = scripts::key(id, name);
        let calls = hook_runs::read_calls(&paths.cache().join(scripts::CALLS), self.month());
        let own: Vec<Run> = calls.iter().filter(|run| run.hook() == key).collect();
        let mut codes: BTreeMap<i32, u32> = BTreeMap::new();
        for code in own
            .iter()
            .filter_map(|run| run.code())
            .filter(|one| *one != 0)
        {
            *codes.entry(code).or_default() += 1;
        }
        let many = |of: &dyn Fn(&Run) -> bool| {
            u32::try_from(own.iter().filter(|run| of(run)).count()).unwrap_or(u32::MAX)
        };
        let ended = Ended {
            of: many(&|run| tried(run.outcome())),
            amiss: many(&|run| went_wrong(*run)),
            late: many(&|run| run.outcome() == Outcome::TimedOut),
            code: codes.into_iter().max_by_key(|(_, many)| *many),
        };
        let meter = hook_meter::measured_with(&calls, self.now, &self.zone, &|_| None)
            .into_iter()
            .find(|one| one.hook == key);
        Ok(Facts {
            notes: meter.map_or_else(Vec::new, |meter| self.notes(&meter, &ended)),
            all: own
                .into_iter()
                .map(|run| ran(run, outside(), went_wrong(run)))
                .collect(),
            ..Facts::default()
        })
    }

    fn notes(&self, meter: &Meter, ended: &Ended) -> Vec<ActivityNote> {
        let locale = held(self.session).locale.clone();
        let lang = crate::native::lang(locale.as_deref());
        let note = |said, tone| ActivityNote { said, tone };
        let mut notes = Vec::new();
        if ended.of > 0 {
            let good = ended.of.saturating_sub(ended.amiss).to_string();
            let tone = match ended.amiss {
                0 => NoteTone::Good,
                amiss if amiss.saturating_mul(OFTEN_AMISS) >= ended.of => NoteTone::Warning,
                _ => NoteTone::Plain,
            };
            let vars = [("good", good.as_str())];
            let said = i18n::t_count(lang, "core.activity.endedWell", ended.of.into(), &vars);
            notes.push(note(said, tone));
        }
        if let (Some(typical), Some(slow)) = (meter.times.typical_ms, meter.times.slow_ms) {
            let near = meter
                .times
                .slow_share
                .is_some_and(|one| one >= NEAR_THE_LIMIT);
            let (typical, slow) = (spent(lang, typical), spent(lang, slow));
            let vars = [("typical", typical.as_str()), ("slow", slow.as_str())];
            let tone = if near {
                NoteTone::Warning
            } else {
                NoteTone::Plain
            };
            notes.push(note(i18n::t_with(lang, "core.activity.speed", &vars), tone));
        }
        if ended.late > 0 {
            let said = i18n::t_count(lang, "core.activity.late", ended.late.into(), &[]);
            notes.push(note(said, NoteTone::Warning));
        }
        if let Some((code, many)) = ended.code {
            let code = code.to_string();
            let vars = [("code", code.as_str())];
            let said = i18n::t_count(lang, "core.activity.code", many.into(), &vars);
            notes.push(note(said, NoteTone::Warning));
        }
        notes
    }

    fn of_a_task(&self, id: TaskId, window: &Window) -> Result<Facts, Fault> {
        {
            let now = held(self.session);
            let task = task_read(&now.state, self.record, id)?;
            if !self.reaches_list(READ, task) {
                return Err(Refused::Missing.into());
            }
        }
        self.going()?;
        let (log, (state, paths)) =
            unheld_log(self.session, |now| (now.state.clone(), now.paths.clone())).map_err(told)?;
        let task = task_read(&state, self.record, id)?;
        let since = reached_since(&log, &[id].into(), |then| {
            then.tasks.get(&id).map(|one| self.reaches_list(TASKS, one))
        });
        let journal = self.reaches_list(JOURNAL, task);
        let pages: Vec<Page> = story(&log, id)
            .pages
            .into_iter()
            .filter(|page| told_from(since, page.at))
            .filter(|page| match about(&page.chapter) {
                About::Task => true,
                About::Journal => journal,
                About::Other(other) => task_read(&state, self.record, other).is_ok(),
                About::Unsaid => false,
            })
            .collect();
        let by = |page: &Page| self.made_by(&state, Some(&page.by), page.via.as_deref());
        Ok(Facts {
            all: pages
                .iter()
                .filter(|page| window.holds(page.at))
                .map(|page| Fact::of(page.at, DeedKind::Changed, by(page), None))
                .collect(),
            now: self.at_it(&paths, &pages, id, by),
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

struct Ended {
    of: u32,
    amiss: u32,
    late: u32,
    code: Option<(i32, u32)>,
}

impl Fact {
    fn of(at: Timestamp, kind: DeedKind, by: MadeBy, version: Option<String>) -> Self {
        Self {
            at,
            deed: Deed {
                kind,
                at: at.to_string(),
                by,
                version,
                code: None,
                took_ms: None,
            },
            failed: false,
        }
    }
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

fn ran(run: Run<'_>, by: MadeBy, failed: bool) -> Fact {
    let mut fact = Fact::of(run.at(), DeedKind::Ran, by, None);
    fact.failed = failed;
    fact.deed.code = run.code();
    fact.deed.took_ms = run.took_ms();
    fact
}

fn read_by(run: &SkillRun) -> Fact {
    let by = match run.by {
        By::Person => person(),
        By::Agent => MadeBy {
            kind: Maker::Agent,
            name: Some(hand_named(&run.agent)),
        },
    };
    Fact::of(run.at, DeedKind::Read, by, None)
}

fn tried(outcome: Outcome) -> bool {
    !matches!(outcome, Outcome::NotAllowed | Outcome::TurnedOff)
}

fn went_wrong(run: Run<'_>) -> bool {
    amiss(run.outcome()) || run.code().is_some_and(|code| code != 0)
}

fn spent(lang: &str, ms: u64) -> String {
    if ms < 1_000 {
        return format!("{ms} ms");
    }
    let tenths = ms.saturating_add(50) / 100;
    let (whole, tenth) = ((tenths / 10).to_string(), (tenths % 10).to_string());
    let vars = [("whole", whole.as_str()), ("tenth", tenth.as_str())];
    i18n::t_with(lang, "core.activity.seconds", &vars)
}

fn words_in(text: &str) -> u32 {
    let own = tisty_markdown::front::span(text).map_or(0, |at| at.end);
    u32::try_from(text[own..].split_whitespace().count()).unwrap_or(u32::MAX)
}

fn doc_since(log: &[Event], record: &Installed, kept: &Kept) -> Option<Timestamp> {
    let above = kept.hung_from.iter().chain(&kept.page_of);
    let ids: BTreeSet<DocId> = above.copied().chain([kept.id]).collect();
    reached_since(log, &ids, |then| {
        let was = then.docs.get(&kept.id)?;
        let within = |one| doc_judged(then, record, was, one, false);
        Some(within(DOCS) && within(READ))
    })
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

fn laid_out(of: Thing, mut facts: Facts, window: &Window) -> Activity {
    facts.all.retain(|one| window.holds(one.at));
    facts.all.sort_by_key(|one| std::cmp::Reverse(one.at));
    let mut days: BTreeMap<Date, ActivityDay> = window
        .days()
        .map(|day| {
            let empty = ActivityDay {
                day: day.to_string(),
                changes: 0,
                reads: 0,
                runs: 0,
                failed: 0,
                words: facts.words.get(&day).copied(),
            };
            (day, empty)
        })
        .collect();
    for one in &facts.all {
        let Some(day) = days.get_mut(&window.day_of(one.at)) else {
            continue;
        };
        *match one.deed.kind {
            DeedKind::Changed => &mut day.changes,
            DeedKind::Read => &mut day.reads,
            DeedKind::Ran => &mut day.runs,
        } += 1;
        day.failed += u32::from(one.failed);
    }
    let latest = facts.all.into_iter().take(MOST_LATEST);
    Activity {
        of,
        days: days.into_values().collect(),
        latest: latest.map(|one| one.deed).collect(),
        now: facts.now,
        notes: facts.notes,
        score: facts.score,
    }
}

#[cfg(test)]
#[path = "activity_test.rs"]
mod tests;
