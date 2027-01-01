use jiff::Timestamp;
use tisty_core::api::mcp::hook_meter;
use tisty_core::api::mcp::hook_runs::{self, Call as Run, Calls};
use tisty_core::api::programs::scripts;
use tisty_core::event;
use tisty_plugin::calls::{Fault, Refused};

use super::answer::{Looked, Whole};
use super::docs::doc_since;
use super::facts::{Facts, Hand, ran};
use super::weighed::{self, Ended, went_wrong};
use super::window::Window;
use super::{DOCS, READ};
use crate::held;

/// The calls of every script, and what each hung from when it was called.
pub(super) struct Called {
    calls: Calls,
    hung: Vec<Option<event::Thing>>,
}

impl Looked<'_> {
    pub(super) fn of_a_script(&self, name: &str, window: &Window) -> Result<Facts<'_>, Fault> {
        let paths = held(self.session).paths.clone();
        let id = self.pass.id();
        let approved = match scripts::kept(&paths.plugins(), id, name) {
            scripts::Kept::Absent => return Err(Refused::Missing.into()),
            scripts::Kept::Unread => None,
            scripts::Kept::Here(approval) => Some(approval),
        };
        let hangs = approved.as_ref().and_then(|one| one.manner.of.as_ref());
        let since = self.known_since(hangs)?.ok_or(Refused::Missing)?;
        let version = approved
            .as_ref()
            .and_then(|one| hook_runs::version_of(&one.print));
        let key = scripts::key(id, name);
        let Called { calls, hung } = self.seen.scripts.get_or_init(|| {
            let runs = hook_runs::read(&paths.cache().join(scripts::CALLS), self.month());
            Called {
                calls: Calls::of(&runs),
                hung: runs.into_iter().map(|run| run.of).collect(),
            }
        });
        // Its lines are all the same script.
        let its = |run: &Run| {
            scripts::called(run.hook()).is_some_and(|(owner, of, _)| (owner, of) == (id, name))
        };
        let mut known = vec![(hangs, Some(since))];
        let mut own: Vec<Run> = Vec::new();
        for (run, hung) in calls.iter().zip(hung).filter(|(run, _)| its(run)) {
            let hung = hung.as_ref();
            let since = match known.iter().find(|(one, _)| *one == hung) {
                Some((_, since)) => *since,
                None => {
                    let since = self.known_since(hung)?;
                    known.push((hung, since));
                    since
                }
            };
            if since.is_some_and(|since| run.at() >= since) {
                own.push(run);
            }
        }
        // A yes given again is not the first there was.
        let first = own.iter().map(|run| run.at());
        let first = first
            .chain(approved.as_ref().map(|one| one.at.max(since)))
            .min();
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

    /// Since when it may be told of what hangs from that, or nothing when it may not now.
    fn known_since(&self, hangs: Option<&event::Thing>) -> Result<Option<Timestamp>, Fault> {
        let Some(event::Thing::Doc(id) | event::Thing::Entry(id, _)) = hangs else {
            // It is in no folder, so one held to a folder does not reach it.
            let all = self.pass.reaches_tasks(READ, None);
            return Ok(all.then_some(Timestamp::MIN));
        };
        let Whole { log, state, .. } = self.whole()?;
        let kept = state.papers().find(|kept| kept.id == *id);
        let Some(kept) = kept.filter(|kept| self.pass.reaches_doc(state, kept, READ)) else {
            return Ok(None);
        };
        let needs: &[&str] = match self.pass.holds(DOCS) {
            true => &[READ, DOCS],
            false => &[READ],
        };
        let since = doc_since(log, self.pass, kept, needs);
        Ok(Some(since.unwrap_or(self.now)))
    }
}
