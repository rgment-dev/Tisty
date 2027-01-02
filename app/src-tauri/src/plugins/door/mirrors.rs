use tisty_core::State;
use tisty_core::api::syncing::agents;
use tisty_core::api::syncing::mirror::Lands;
use tisty_core::model::{FolderId, Kept};
use tisty_plugin::bridge::{LOCKED, unlocks};
use tisty_plugin::record::Installed;

use super::pass::{Pass, Question};
use super::reach::{Place, held_back, put_away};
use crate::folder_open;
use crate::plugins::kept::mirrors::{BACK, DOCS, Mirrored};

/// A plugin as it stands now, for who judges it with no call of its own. It is a reading of the moment: whoever kept one
/// past its turn would miss what the person takes back.
#[derive(Clone, Copy)]
pub(crate) struct StandsNow<'a>(&'a Installed);

impl<'a> StandsNow<'a> {
    pub(crate) fn of(record: &'a Installed) -> Self {
        Self(record)
    }
}

trait Judged {
    fn record(&self) -> &Installed;

    fn says(&self, question: Question) -> bool;
}

impl Judged for StandsNow<'_> {
    fn record(&self) -> &Installed {
        self.0
    }

    fn says(&self, question: Question) -> bool {
        question.is_yes(self.0)
    }
}

impl Judged for Pass {
    fn record(&self) -> &Installed {
        self.judged()
    }

    fn says(&self, question: Question) -> bool {
        self.asks(question)
    }
}

fn within(
    who: &impl Judged,
    state: &State,
    kept: &Kept,
    permission: &str,
    away: impl FnOnce() -> bool,
) -> bool {
    let record = who.record();
    let place = Place::of(state, record, kept, permission, held_back(record, away));
    // One that may see what is put away was never asked whether this is, so it leans on that.
    let spared = || !unlocks(record) || who.says(Question::Holds(LOCKED.to_owned()));
    who.says(Question::Doc(permission.to_owned(), place)) && spared()
}

/// By that permission, and by the one to read when it holds it.
fn by_both(who: &impl Judged, permission: &str, judged: impl Fn(&str) -> bool) -> bool {
    judged(permission) && (!who.holds(DOCS) || judged(DOCS))
}

impl<T: Judged> Mirrored for T {
    fn holds(&self, permission: &str) -> bool {
        self.says(Question::Holds(permission.to_owned()))
    }

    fn reaches(&self, state: &State, kept: &Kept, permission: &str) -> bool {
        by_both(self, permission, |one| {
            within(self, state, kept, one, || put_away(state, kept))
        })
    }

    fn still_reaches(&self, state: &State, kept: &Kept, permission: &str) -> bool {
        by_both(self, permission, |one| {
            within(self, state, kept, one, || state.shut(kept.id))
        })
    }

    fn still_sees(&self, state: &State, folder: FolderId, permission: &str) -> bool {
        let within = |one: &str| {
            let place = Place::of_folder(state, self.record(), folder, one);
            let in_it = |kept: &&Kept| kept.folder == Some(folder);
            self.says(Question::Doc(one.to_owned(), place))
                || (state.papers().filter(in_it)).any(|kept| self.still_reaches(state, kept, one))
        };
        state.folders.contains_key(&folder) && by_both(self, permission, within)
    }

    fn knows_of(&self, state: &State, kept: &Kept) -> bool {
        let any = ["mirror.out", BACK];
        any.iter()
            .any(|one| self.holds(one) && self.still_reaches(state, kept, one))
    }

    fn goes_on_with(&self, state: &State, kept: &Kept) -> bool {
        within(self, state, kept, BACK, || state.shut(kept.id))
    }

    fn brings_to(&self, state: &State, lands: Lands) -> bool {
        let open = |at| {
            state.folders.contains_key(&at)
                && !agents::holds_folder(state, at)
                && folder_open(state, at, true).is_ok()
        };
        let place = Place::into(state, lands.folder, false);
        lands.folder.is_none_or(open) && self.says(Question::Doc(BACK.to_owned(), place))
    }
}

#[cfg(test)]
#[path = "mirrors_test.rs"]
mod tests;
