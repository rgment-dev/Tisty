//! What a text names by the id or the file of something the person keeps from agents, and what is told in its place.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::About;
use super::gate::{Gate, task_at};
use super::labels::{self, OUT_OF_SIGHT, Sight, plain};
use crate::references::Aim;

/// A name any shorter could stand inside any word, so it is looked for only as a word of its own.
const WITHIN_FROM: usize = 8;

/// How a thing stands to whoever is told: the person's own, another person's, or kept from agents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    Own,
    Theirs,
    Away,
}

#[derive(Default)]
pub(super) struct Names {
    /// By the id of each thing, and by the file of each document.
    marks: HashMap<String, About>,
    /// How each mark looked for inside a word begins, and how long they are.
    heads: HashSet<[u8; WITHIN_FROM]>,
    sizes: BTreeSet<usize>,
    judged: RefCell<BTreeMap<About, Standing>>,
}

fn head_of(bytes: &[u8]) -> Option<[u8; WITHIN_FROM]> {
    bytes.first_chunk().copied()
}

/// Every run of letters that could be an id or the name of a file.
fn runs(text: &str) -> impl Iterator<Item = &str> {
    text.split(|one: char| !(one.is_ascii_alphanumeric() || matches!(one, '_' | '-')))
        .map(|one| one.trim_matches(['-', '_']))
        .filter(|one| !one.is_empty())
}

/// Every line the text has, each with how it ends.
pub(super) fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split_inclusive('\n')
}

pub(super) fn ends(line: &str) -> &str {
    &line[line.trim_end_matches(['\n', '\r']).len()..]
}

impl Names {
    fn marked(&mut self, mark: &str, about: About) {
        let mark = mark.to_lowercase();
        if let Some(head) = head_of(mark.as_bytes()) {
            self.heads.insert(head);
            self.sizes.insert(mark.len());
        }
        self.marks.insert(mark, about);
    }

    /// Each mark a text holds, the longest where several begin alike, with the thing it is of.
    fn held_in<'t>(&self, text: &'t str) -> impl Iterator<Item = (&'t str, About)> {
        let short = |one: &&str| one.len() < WITHIN_FROM;
        let alone = runs(text).filter(short);
        let within = (0..text.len()).filter_map(|at| {
            let head = head_of(&text.as_bytes()[at..])?;
            self.heads.contains(&head).then_some(())?;
            let sizes = self.sizes.iter().rev();
            sizes
                .filter_map(|long| text.get(at..at + long))
                .find(|one| self.marks.contains_key(*one))
        });
        alone
            .chain(within)
            .filter_map(|one| Some((one, *self.marks.get(one)?)))
    }
}

impl Gate<'_> {
    fn names(&self) -> &Names {
        self.names.get_or_init(|| {
            let state = self.state();
            let mut all = Names::default();
            let thrown = state.trash.values().map(|one| &one.kept);
            for one in state.docs.values().chain(thrown) {
                all.marked(&one.file, About::Doc(one.id));
                all.marked(&one.id.to_string(), About::Doc(one.id));
            }
            for id in state.tasks.keys() {
                all.marked(&id.to_string(), About::Task(*id));
            }
            all
        })
    }

    fn standing(&self, about: About) -> Standing {
        let judged = &self.names().judged;
        if let Some(known) = judged.borrow().get(&about) {
            return *known;
        }
        let theirs = match about {
            About::Task(id) => self.task(id).map(|one| self.titled_by_another(one)),
            About::Doc(id) => self.doc(id).map(|one| self.theirs(one)),
        };
        let standing = match theirs {
            None => Standing::Away,
            Some(true) => Standing::Theirs,
            Some(false) => Standing::Own,
        };
        judged.borrow_mut().insert(about, standing);
        standing
    }

    /// Where a document named between double brackets is, by its id or its file as the app follows it.
    pub(super) fn called(&self, name: &str) -> Option<String> {
        match self.names().marks.get(&name.to_lowercase())? {
            About::Doc(id) => self.doc(*id).map(|one| self.doc_at(one)),
            About::Task(_) => None,
        }
    }

    /// Whether a text says the id or the file of something kept from agents, wherever in it that stands.
    pub(super) fn names_what_is_away(&self, text: &str) -> bool {
        let written = text.to_lowercase();
        let read = plain(text).to_lowercase();
        let away = |text: &str| {
            let names = self.names();
            names
                .held_in(text)
                .any(|(mark, about)| match self.standing(about) {
                    Standing::Own => false,
                    Standing::Away => true,
                    // Their id is the address it is given; the name of the file is theirs.
                    Standing::Theirs => !mark.eq_ignore_ascii_case(&about.id().to_string()),
                })
        };
        away(&written) || (read != written && away(&read))
    }

    /// What may be told of where a link of Tisty's leads.
    fn seen(&self, target: &str) -> Sight {
        let about = match Aim::at(self.state(), target) {
            Aim::Task(id) => Some(About::Task(id)),
            Aim::Doc { id, .. } => id.parse().ok().map(About::Doc),
            Aim::Odd(at) if labels::of_tisty(&at).is_some() => None,
            _ => return Sight::Whole,
        };
        match about.map(|one| (one, self.standing(one))) {
            Some((_, Standing::Own)) => Sight::Whole,
            Some((one, Standing::Theirs)) => match self.addressed(one) {
                Some(address) => Sight::Unnamed(address),
                None => Sight::Nothing,
            },
            Some((_, Standing::Away)) | None => Sight::Nothing,
        }
    }

    /// Whether words left earlier lead to what may no longer be told, or name it by its id or its file.
    pub(super) fn leads_out_of_sight(&self, text: &str) -> bool {
        let line = crate::text::drawn_line(text);
        let gone = Cell::new(false);
        let seen = |target: &str| {
            let sight = self.seen(target);
            gone.set(gone.get() || sight == Sight::Nothing);
            sight
        };
        labels::hidden(&line, seen, labels::unnamed);
        let erased = |one: &str| one.parse().is_ok_and(|id| self.state().is_erased(id));
        gone.get() || self.names_what_is_away(&line) || runs(&line).any(erased)
    }

    fn addressed(&self, about: About) -> Option<String> {
        match about {
            About::Task(id) => self.task(id).map(task_at),
            About::Doc(id) => self.doc(id).map(|one| self.doc_at(one)),
        }
    }

    pub(super) fn out_of_sight(&self, text: &str) -> String {
        let told = labels::hidden(text, |target| self.seen(target), labels::unnamed);
        self.nothing_left(told)
    }

    /// Words to be kept and told later, when what they lead to may no longer be told: each link by its address alone.
    pub(super) fn by_address(&self, text: &str) -> String {
        let seen = |target: &str| match self.seen(target) {
            Sight::Whole => match self.address(target) {
                Some(address) => Sight::Unnamed(address),
                None => Sight::Whole,
            },
            other => other,
        };
        self.nothing_left(labels::hidden(text, seen, str::to_owned))
    }

    /// Each word that says the id or the file of what is kept from agents goes, and the whole line when it still says it.
    pub(super) fn nothing_left(&self, told: String) -> String {
        if !self.names_what_is_away(&told) {
            return told;
        }
        let bare = |line: &str| -> String {
            let words = line.split_inclusive(char::is_whitespace);
            words
                .map(|word| match self.names_what_is_away(word) {
                    true => format!("{OUT_OF_SIGHT}{}", &word[word.trim_end().len()..]),
                    false => word.to_owned(),
                })
                .collect()
        };
        lines(&told)
            .map(|line| match self.names_what_is_away(line) {
                true => Some(bare(line))
                    .filter(|told| !self.names_what_is_away(told))
                    .unwrap_or_else(|| format!("{OUT_OF_SIGHT}{}", ends(line))),
                false => line.to_owned(),
            })
            .collect()
    }
}
