use std::collections::BTreeSet;

use jiff::Timestamp;
use tisty_core::api::mcp::hook_meter::amiss;
use tisty_core::api::mcp::hook_runs::{self, Call as Run};
use tisty_core::model::DocId;
use tisty_plugin::calls::Fault;
use tisty_plugin::calls::activity::MOST_SHARES;

use super::answer::{Hooks, Looked, Whole};
use super::docs::Doc;
use super::facts::{Facts, Hand, ran, read_by, told_from};
use super::strangers::{Names, strangers};
use super::weighed::{self, Ended};
use super::window::Window;
use crate::answers::skill_names::{Told, borne, next_day};
use crate::held;
use crate::plugins::kept::found::doc_named;

/// Whether the calls of a name are of one document alone.
enum Alone {
    Always,
    Since(Timestamp),
    /// Something out of reach has that name, or may have it.
    Not,
}

impl Looked<'_> {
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

    pub(super) fn called(&self, doc: &Doc<'_>, facts: &mut Facts<'_>) -> Result<(), Fault> {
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

    pub(super) fn hooked<'a>(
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
}
