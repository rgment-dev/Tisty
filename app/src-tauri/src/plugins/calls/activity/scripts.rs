use tisty_core::api::mcp::hook_meter;
use tisty_core::api::mcp::hook_runs::{self, Call as Run};
use tisty_core::api::programs::scripts;
use tisty_core::event;
use tisty_plugin::calls::{Fault, Refused};

use super::READ;
use super::answer::Looked;
use super::facts::{Facts, Hand, ran};
use super::weighed::{self, Ended, went_wrong};
use super::window::Window;
use crate::held;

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
        if !self.reaches_script(hangs) {
            return Err(Refused::Missing.into());
        }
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

    fn reaches_script(&self, hangs: Option<&event::Thing>) -> bool {
        let Some(event::Thing::Doc(id) | event::Thing::Entry(id, _)) = hangs else {
            // It is in no folder, so one held to a folder does not reach it.
            return self.pass.reaches_tasks(READ, None);
        };
        let state = &held(self.session).state;
        let kept = state.papers().find(|kept| kept.id == *id);
        kept.is_some_and(|kept| self.pass.reaches_doc(state, kept, READ))
    }
}
