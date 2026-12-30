use std::cell::{Cell, OnceCell};

use jiff::Timestamp;
use tisty_share_proto::identity::Person;

use super::labels;
use super::names::Names;
use super::{About, Asking};
use crate::event::DeviceId;
use crate::model::{DocId, Kept, StepId, Task, TaskId};
use crate::policy::{self, Classes, Sight};
use crate::references::Aim;
use crate::state::State;
use crate::text::hides;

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
    pub(super) key: [u8; 32],
    pub(super) about: String,
    pub(super) given: Cell<usize>,
    /// Several people answer for the machines of this store, and this one for none of them.
    unknown: bool,
    pub(super) names: OnceCell<Names>,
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
            unknown: false,
            names: OnceCell::new(),
        };
        let mut people = state
            .heard
            .keys()
            .flat_map(|one| state.persons.answers_to(one));
        let first = people.next();
        gate.unknown = gate.me.is_none() && people.any(|one| Some(one) != first);
        gate.shared = state.heard.keys().any(|one| gate.stranger(one));
        gate
    }

    pub(super) fn state(&self) -> &'a State {
        self.asking.state
    }

    /// By the key, since anyone can take a name. A machine that answers to nobody is the person's.
    pub(super) fn stranger(&self, device: &DeviceId) -> bool {
        let makers = self.state().persons.answers_to(device);
        let mine = self
            .me
            .as_ref()
            .map_or(!self.unknown, |me| makers.contains(me));
        !makers.is_empty() && !mine
    }

    pub(super) fn task(&self, id: TaskId) -> Option<&'a Task> {
        let state = self.state();
        let sheltered = |one: &Task| {
            let whole = one.part_of.and_then(|whole| state.tasks.get(&whole));
            whole.is_some_and(|whole| whole.hidden)
        };
        let task = state.tasks.get(&id)?;
        let task = match task.twin_of {
            // Hidden by itself, a copy is not told through the one that shows it.
            Some(_) if task.put_away() || sheltered(task) => return None,
            Some(twin) => state.tasks.get(&twin)?,
            None => task,
        };
        (!task.folded() && !sheltered(task)).then_some(task)
    }

    pub(super) fn doc(&self, id: DocId) -> Option<&'a Kept> {
        let state = self.state();
        let kept = state.docs.get(&id)?;
        let up = kept.page_of.and_then(|up| state.docs.get(&up));
        let docs = &self.asking.paths.docs();
        let shown = |one: &Kept| {
            self.classes.of(one) != policy::DIARY
                && self.classes.policy(state, one).sight() == Sight::Shown
                && crate::diary::came_from(docs, state, one).is_none()
                && state
                    .of_a_task(one)
                    .is_none_or(|task| self.task(task).is_some())
        };
        (shown(kept) && up.is_none_or(shown)).then_some(kept)
    }

    pub(super) fn notes_kept_on(&self, kept: &Kept) -> bool {
        self.classes.policy(self.state(), kept).notes
    }

    /// Gives every half of what an agent leaves its own marks, so the same words read the same whichever comes with them.
    pub(super) fn marks_from(&self, nth: usize) {
        self.given.set(nth);
    }

    /// Whether the pages of a task go with it: one that came from the diary asks as the diary does.
    pub(super) fn pages_told(&self, task: &Task) -> bool {
        let state = self.state();
        let own = crate::task_docs::of(state, crate::task_docs::owner(state, task.id));
        own.into_iter()
            .chain(crate::task_docs::step_pages_of(state, task.id))
            .all(|one| self.doc(one.id).is_some())
    }

    fn edited_by_another(&self, kept: &'a Kept) -> Option<&'a str> {
        let state = self.state();
        state
            .editor_of(kept)
            .filter(|hand| !state.mine_to_write(hand))
    }

    /// Never by the name: a name is told only once this is known.
    pub(super) fn theirs(&self, kept: &'a Kept) -> bool {
        self.state().theirs(kept, self.me.as_ref())
            || self.edited_by_another(kept).is_some()
            || kept.wrote_by.as_ref().is_some_and(|by| self.stranger(by))
    }

    /// Whose a document is when it is not the person's, or whoever last wrote in it.
    pub(super) fn author(&self, kept: &'a Kept) -> Option<String> {
        if !self.theirs(kept) {
            return None;
        }
        let edited = self.edited_by_another(kept);
        let name = edited.or(kept.by.as_deref()).unwrap_or_default();
        Some(match self.said(name, AUTHOR_AT_MOST) {
            none if none.is_empty() => SOMEONE.to_owned(),
            name => name,
        })
    }

    /// Whose words these are when they may be another person's: what was written over does not say by whom.
    pub(super) fn another(&self, by: Option<&DeviceId>) -> Option<String> {
        (self.shared || by.is_some_and(|by| self.stranger(by))).then(|| SOMEONE.to_owned())
    }

    pub(super) fn titled_by_another(&self, task: &Task) -> bool {
        self.another(task.created_by.as_ref()).is_some()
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

    pub(super) fn title_of_doc(&self, kept: &'a Kept, most: usize) -> Titled {
        match self.author(kept) {
            Some(author) => Titled::Theirs(author),
            None => Titled::Own(self.said(kept.title.as_deref().unwrap_or_default(), most)),
        }
    }

    /// Words as one line: links as what they say, nothing out of sight named, no secret, nothing that hides or turns what
    /// follows. Hidden before it is cut, or half a secret would no longer read as one.
    pub(super) fn said(&self, text: &str, most: usize) -> String {
        let shown = labels::bare(&self.whole(text));
        cut(&self.on_one_line(&shown), most)
    }

    // Looked at again once on one line: a secret and what names it may have stood on two, and an id in two pieces.
    fn on_one_line(&self, text: &str) -> String {
        let line = self.veiled(&crate::text::drawn_line(text));
        self.nothing_left(crate::text::drawn_line(&line))
    }

    /// Words to be kept and told later, on one line and with each link by its address alone.
    pub(super) fn to_keep(&self, text: &str, most: usize) -> String {
        let kept = self.told_lines(text).concat();
        let line = self.on_one_line(&self.by_address(&kept));
        labels::unbroken(cut(&line, most))
    }

    /// Words with their own lines, for what is sent whole.
    pub(super) fn whole(&self, text: &str) -> String {
        self.told_lines(text).concat()
    }

    /// The same words, each on the line it is written on: a secret of many lines leaves the others empty.
    pub(super) fn line_by_line(&self, text: &str) -> String {
        let lines = self.told_lines(text);
        lines
            .iter()
            .flat_map(|one| [one.trim_end_matches(['\n', '\r']), "\n"])
            .collect()
    }

    /// Cut only once it is told to be a hash: half of anything else could be half a secret.
    pub(super) fn hash(&self, sha: &str) -> String {
        match sha.chars().all(|one| one.is_ascii_hexdigit()) {
            true => sha.chars().take(9).collect(),
            false => self.said(sha, 20),
        }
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
    pub(super) fn doc_at(&self, kept: &'a Kept) -> String {
        match self.theirs(kept) {
            true => format!("tisty:doc/{}", kept.id),
            false => format!("tisty:doc/{}", kept.file),
        }
    }

    fn led(&self, at: &str) -> Option<String> {
        if self.names_what_is_away(at) {
            return None;
        }
        let kept = self.veiled(at);
        let plain = !kept.chars().any(hides);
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
