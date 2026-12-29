use std::cell::Cell;

use jiff::Timestamp;
use tisty_share_proto::identity::Person;

use super::labels::{self, Sight as Seen};
use super::{About, Asking};
use crate::event::DeviceId;
use crate::model::{DocId, Kept, StepId, Task, TaskId};
use crate::policy::{self, Classes, Sight};
use crate::references::Aim;
use crate::state::State;
use crate::veiled::{Hides, Seal, veiled};

const AUTHOR_AT_MOST: usize = 40;
const ADDRESS_AT_MOST: usize = 300;
const SOMEONE: &str = "someone else";

/// The one way out: every word and address of the index, the memory and what goes with them comes from here.
pub(super) struct Gate<'a> {
    pub(super) asking: &'a Asking<'a>,
    classes: Classes,
    me: Option<Person>,
    /// Another person writes in this very store, where a step or a new title does not say whose it is.
    pub(super) shared: bool,
    key: [u8; 32],
    about: String,
    given: Cell<usize>,
}

/// A title as it may be told: in its own words, or only whose it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Titled {
    Own(String),
    Theirs(String),
}

impl<'a> Gate<'a> {
    pub(super) fn new(asking: &'a Asking<'a>, about: About) -> Self {
        let state = asking.state;
        let me = state.persons.person(asking.me);
        let mut gate = Self {
            asking,
            classes: Classes::read(&asking.paths.docs(), state),
            me,
            shared: false,
            key: super::key_of(asking.paths),
            about: match about {
                About::Task(id) | About::Doc(id) => id.to_string(),
            },
            given: Cell::new(0),
        };
        gate.shared = state.heard.keys().any(|one| gate.stranger(one));
        gate
    }

    pub(super) fn state(&self) -> &'a State {
        self.asking.state
    }

    /// By the key, since anyone can take a name. A machine that answers to nobody is the person's.
    pub(super) fn stranger(&self, device: &DeviceId) -> bool {
        let makers = self.state().persons.answers_to(device);
        self.me
            .as_ref()
            .is_some_and(|me| !makers.is_empty() && !makers.contains(me))
    }

    pub(super) fn task(&self, id: TaskId) -> Option<&'a Task> {
        let state = self.state();
        let task = state.tasks.get(&id)?;
        let task = match task.twin_of {
            Some(twin) => state.tasks.get(&twin)?,
            None => task,
        };
        let sheltered = task
            .part_of
            .and_then(|whole| state.tasks.get(&whole))
            .is_some_and(|whole| whole.hidden);
        (!task.folded() && !sheltered).then_some(task)
    }

    pub(super) fn doc(&self, id: DocId) -> Option<&'a Kept> {
        let state = self.state();
        let kept = state.docs.get(&id)?;
        let up = kept.page_of.and_then(|up| state.docs.get(&up));
        let shown = |one: &Kept| {
            self.classes.of(one) != policy::DIARY
                && self.classes.policy(state, one).sight() == Sight::Shown
        };
        let of_a_hidden_task = state
            .of_a_task(kept)
            .is_some_and(|task| self.task(task).is_none());
        (shown(kept) && up.is_none_or(shown) && !of_a_hidden_task).then_some(kept)
    }

    pub(super) fn notes_kept_on(&self, kept: &Kept) -> bool {
        self.classes.policy(self.state(), kept).notes
    }

    /// Gives every half of what an agent leaves its own marks, so the same words read the same whichever comes with them.
    pub(super) fn marks_from(&self, nth: usize) {
        self.given.set(nth);
    }

    /// What may be told of where a link of Tisty's leads.
    fn seen(&self, target: &str) -> Seen {
        let theirs = match Aim::at(self.state(), target) {
            Aim::Task(id) => self.task(id).map(|one| self.titled_by_another(one)),
            Aim::Doc { id, .. } => {
                let kept = id.parse().ok().and_then(|id| self.doc(id));
                kept.map(|one| self.author(one).is_some())
            }
            _ => Some(false),
        };
        match theirs {
            Some(false) => Seen::Whole,
            Some(true) => Seen::Unnamed,
            None => Seen::Nothing,
        }
    }

    /// Whose a document is when it is not the person's, or whoever last wrote in it.
    pub(super) fn author(&self, kept: &Kept) -> Option<String> {
        let state = self.state();
        let edited = state
            .editor_of(kept)
            .filter(|hand| !state.mine_to_write(hand));
        if !state.theirs(kept, self.me.as_ref()) && edited.is_none() {
            return None;
        }
        let name = edited.or(kept.by.as_deref()).unwrap_or_default();
        Some(match self.said(name, AUTHOR_AT_MOST) {
            none if none.is_empty() => SOMEONE.to_owned(),
            name => name,
        })
    }

    /// Whose words these are when a machine of another person wrote them.
    pub(super) fn another(&self, by: Option<&DeviceId>) -> Option<String> {
        by.is_some_and(|by| self.stranger(by))
            .then(|| SOMEONE.to_owned())
    }

    fn titled_by_another(&self, task: &Task) -> bool {
        self.shared || self.another(task.created_by.as_ref()).is_some()
    }

    pub(super) fn title_of(&self, task: &Task, most: usize) -> Titled {
        match self.titled_by_another(task) {
            true => Titled::Theirs(SOMEONE.to_owned()),
            false => Titled::Own(self.said(&task.title, most)),
        }
    }

    pub(super) fn step_said(&self, task: &Task, step: StepId, most: usize) -> Titled {
        match (self.shared, task.step(step)) {
            (false, Some(one)) => Titled::Own(self.said(&one.text, most)),
            _ => Titled::Theirs(SOMEONE.to_owned()),
        }
    }

    pub(super) fn title_of_doc(&self, kept: &Kept, most: usize) -> Titled {
        match self.author(kept) {
            Some(author) => Titled::Theirs(author),
            None => Titled::Own(self.said(kept.title.as_deref().unwrap_or_default(), most)),
        }
    }

    /// Words as one line: links as what they say, nothing out of sight named, no secret, nothing that hides or turns what
    /// follows. Hidden before it is cut, or half a secret would no longer read as one.
    pub(super) fn said(&self, text: &str, most: usize) -> String {
        let shown = labels::bare(&self.out_of_sight(text));
        let line = crate::text::drawn_line(&self.veiled(&shown));
        cut(&crate::text::drawn_line(&self.veiled(&line)), most)
    }

    /// Words with their own lines, for what is sent whole.
    pub(super) fn whole(&self, text: &str) -> String {
        self.veiled(&self.out_of_sight(text))
    }

    fn out_of_sight(&self, text: &str) -> String {
        let text = labels::hidden(text, |target| self.seen(target));
        self.wikis_hidden(text)
    }

    fn wikis_hidden(&self, text: String) -> String {
        use tisty_markdown::named::{Named, spots};
        if !text.contains("[[") {
            return text;
        }
        let mut out = text.clone();
        for spot in spots(&text).into_iter().rev() {
            if let Named::Wiki(title) = &spot.named
                && self.titled_out_of_sight(title)
            {
                out.replace_range(spot.at, labels::OUT_OF_SIGHT);
            }
        }
        out
    }

    fn titled_out_of_sight(&self, title: &str) -> bool {
        let state = self.state();
        let sought = crate::text::folded(title.trim());
        let alike = |said: &str| crate::text::folded(said.trim()) == sought;
        let docs = state.docs.values().filter(|one| {
            one.title.as_deref().is_some_and(alike)
                && (self.doc(one.id).is_none() || self.author(one).is_some())
        });
        let tasks = state
            .tasks
            .values()
            .filter(|one| alike(&one.title) && self.task(one.id).is_none());
        docs.count() + tasks.count() > 0
    }

    fn veiled(&self, text: &str) -> String {
        let nth = self.given.replace(self.given.get() + 1);
        let seal = Seal::new(self.key, format!("agent context {} {nth}", self.about));
        veiled(text, Hides::Known, &seal).text
    }

    /// An address on one line, or none when what is left of it leads nowhere.
    pub(super) fn address(&self, target: &str) -> Option<String> {
        let state = self.state();
        match Aim::at(state, target) {
            Aim::Task(id) => self.task(id).map(task_at),
            Aim::Doc { id, .. } => self.doc(id.parse().ok()?).map(|one| self.doc_at(one)),
            Aim::File(at) => self.led(&at),
            Aim::Web(url) => self.led(&url),
            Aim::Odd(_) => None,
        }
    }

    /// Another person may have chosen the name of the file, so theirs is named by its id.
    pub(super) fn doc_at(&self, kept: &Kept) -> String {
        match self.author(kept) {
            Some(_) => format!("tisty:doc/{}", kept.id),
            None => format!("tisty:doc/{}", kept.file),
        }
    }

    fn led(&self, at: &str) -> Option<String> {
        let kept = self.veiled(at);
        let plain = kept
            .chars()
            .all(|one| !one.is_whitespace() && !one.is_control() && !crate::text::drawn_blank(one));
        (plain && kept.chars().count() <= ADDRESS_AT_MOST).then_some(kept)
    }

    pub(super) fn minute(&self, at: Timestamp) -> String {
        let zoned = at.to_zoned_datetime(self.asking.zone.clone());
        zoned.strftime("%Y-%m-%dT%H:%M").to_string()
    }

    pub(super) fn day(&self, at: Timestamp) -> String {
        let zoned = at.to_zoned_datetime(self.asking.zone.clone());
        zoned.strftime("%Y-%m-%d").to_string()
    }

    /// Told apart from anything a text could say of itself, for what marks where another person's words begin and end.
    pub(super) fn seal_of(&self, id: &str) -> String {
        use sha2::{Digest, Sha256};
        let mut hashed = Sha256::new();
        hashed.update(self.key);
        hashed.update(id.as_bytes());
        crate::signing::hexed(&hashed.finalize())
            .chars()
            .take(16)
            .collect()
    }
}

pub(super) fn task_at(task: &Task) -> String {
    format!("tisty:task/{}", task.id)
}

pub(super) fn cut(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let kept: String = text.chars().take(most.saturating_sub(1)).collect();
    // A mark cut in half would no longer read as Tisty's, and one word past the room has nowhere to break.
    let whole = kept.rsplit_once(' ').map_or("", |(before, _)| before);
    let whole = match whole.chars().count() * 2 < most && !crate::veiled::holds_a_mark(text) {
        true => kept.as_str(),
        false => whole,
    };
    format!("{}…", whole.trim_end())
}
