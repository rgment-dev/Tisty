use std::collections::BTreeSet;

use tisty_core::Paths;
use tisty_core::api::documents::reached_since::reached_since;
use tisty_core::api::tasks::seats;
use tisty_core::api::tasks::story::{Chapter, Page, story};
use tisty_core::model::{Task, TaskId};
use tisty_plugin::bridge::{Target, holds, reaches};
use tisty_plugin::calls::activity::DeedKind;
use tisty_plugin::calls::things::{MadeBy, Maker};
use tisty_plugin::calls::{Fault, Refused};

use super::answer::{Looked, Whole};
use super::facts::{Fact, Facts, Hand, told_from};
use super::window::Window;
use super::{JOURNAL, READ, TASKS};
use crate::plugin_bridge::lacks;
use crate::plugins::door::reach::task_read;
use crate::plugins::kept::found::list_of;

impl Looked<'_> {
    pub(super) fn of_a_task(&self, id: TaskId, window: &Window) -> Result<Facts<'_>, Fault> {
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
