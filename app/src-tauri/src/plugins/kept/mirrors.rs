use tisty_core::State;
use tisty_core::api::syncing::mirror::Lands;
use tisty_core::event::Whose;
use tisty_core::model::{FolderId, Kept};
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::things::{Outcome, Settled};
use tisty_plugin::record::Installed;

use crate::plugins::kept::passing::Outlets;
use crate::plugins::kept::stored::Store;

pub(crate) mod allowed;
pub(crate) mod asked;
pub(crate) mod clashes;
pub(crate) mod comparing;
pub(crate) mod dropping;
pub(crate) mod earlier;
pub(crate) mod foreseen;
pub(crate) mod found;
pub(crate) mod going_over;
pub(crate) mod here;
pub(crate) mod kept;
pub(crate) mod keys;
pub(crate) mod list;
pub(crate) mod naming;
pub(crate) mod pausing;
pub(crate) mod taking;
pub(crate) mod titled;
pub(crate) mod unborn;
pub(crate) mod waking;
pub(crate) mod whys;
pub(crate) mod yeses;

pub(crate) const DOCS: &str = "docs.read";
pub(crate) const BACK: &str = "mirror.in";

/// What tells how any plugin stands now. Only the door makes one, and whoever looks at the plugins of others is given it.
pub(crate) type Judging = for<'a> fn(&'a Installed) -> Box<dyn Mirrored + 'a>;

/// What the mirrors ask of a plugin. They are told yes or no, and never what it was granted.
pub(crate) trait Mirrored {
    fn id(&self) -> &str;

    fn whose(&self) -> Whose;

    /// Whether it is one of 1.1.
    fn speaks_next(&self) -> bool;

    fn holds(&self, permission: &str) -> bool;

    /// What it is told without that permission.
    fn lacks(&self, permission: &'static str) -> Refused;

    /// What it keeps for itself, in the parts it may use.
    fn store(&self) -> Store<'_>;

    /// What tells who reads a password it is given.
    fn outlets(&self) -> Outlets;

    /// For a sheet to tell, once the person answers, whether it is still the one that asked.
    fn as_it_asked(&self) -> AsItAsked;

    /// What the plugin could not read by itself is not there for it, and a folder the person narrowed its reading to
    /// holds here too.
    fn reaches(&self, state: &State, kept: &Kept, permission: &str) -> bool;

    /// The same of what may be in a mirror already: what the person put away since stays in it, and there it waits.
    fn still_reaches(&self, state: &State, kept: &Kept, permission: &str) -> bool;

    /// Whether the plugin sees the folder of a mirror it set. One it does not see is as one that is not there: what is in
    /// a folder below it, which it may see, would tell that the one above holds it.
    fn still_sees(&self, state: &State, folder: FolderId, permission: &str) -> bool;

    /// Whether a folder is there for it by that permission, by itself or by a document in it.
    fn knows_folder(&self, state: &State, folder: FolderId, permission: &str) -> bool;

    /// Whether some permission of the mirrors lets the plugin see that a document is there.
    fn knows_of(&self, state: &State, kept: &Kept) -> bool;

    /// Whether a mirror goes on with a document that came by it. That takes no permission to read it, and gives none.
    fn goes_on_with(&self, state: &State, kept: &Kept) -> bool;

    /// Whether what a mirror of it brings may go to that folder: one that is there, not put away, not of an assistant, and
    /// where the person lets it bring.
    fn brings_to(&self, state: &State, lands: Lands) -> bool;

    /// What judges the other plugins it shares this computer with, each as it stands now.
    fn judging(&self) -> Judging;
}

/// A plugin and all it could do when it asked. It goes on only while it is the same, and then as it stands by then.
#[derive(Debug, Clone)]
pub(crate) struct AsItAsked {
    record: Installed,
    judging: Judging,
}

impl AsItAsked {
    pub(crate) fn of(record: &Installed, judging: Judging) -> Self {
        Self {
            record: record.clone(),
            judging,
        }
    }

    /// Only to tell whether what was asked for changed: what may be done now is judged by the plugin as it stands.
    pub(crate) fn as_it_was(&self) -> Box<dyn Mirrored + '_> {
        (self.judging)(&self.record)
    }

    pub(crate) fn goes_on<'a>(&self, now: &'a Installed) -> Option<Box<dyn Mirrored + 'a>> {
        (self.record == *now).then(|| (self.judging)(now))
    }
}

pub(crate) fn settled(answer: Outcome) -> Settled {
    Settled {
        answer,
        things: Vec::new(),
        print: None,
        review: None,
    }
}
