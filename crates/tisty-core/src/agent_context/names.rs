//! What a text calls by a name the person keeps from agents, and what is told in its place.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

use super::About;
use super::gate::{Gate, task_at};
use super::labels::{self, OUT_OF_SIGHT, Sight, plain};
use crate::references::Aim;

/// How a thing stands to whoever is told: the person's own, another person's, or kept from agents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    Own,
    Theirs,
    Away,
}

#[derive(Default)]
pub(super) struct Names {
    titles: HashMap<String, Vec<About>>,
    /// By the id of each thing, and by the file of each document.
    marks: HashMap<String, About>,
    judged: RefCell<BTreeMap<About, Standing>>,
}

/// What a name written in a text may stand for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Meant {
    Told(Vec<About>),
    Away,
    Nothing,
}

/// A title by its letters and digits, however its marks, blanks and case are written.
fn lettered(title: &str) -> String {
    let title = plain(title).to_lowercase();
    let letters: String = title.chars().filter(|one| one.is_alphanumeric()).collect();
    match letters.is_empty() {
        true => crate::text::folded(title.trim()),
        false => letters,
    }
}

fn words(text: &str) -> String {
    let text = text.to_lowercase();
    let words = text.split(|one: char| !one.is_alphanumeric());
    let words: Vec<&str> = words.filter(|one| !one.is_empty()).collect();
    format!(" {} ", words.join(" "))
}

/// Every run of letters that could be an id or the name of a file.
fn marks_in(text: &str) -> impl Iterator<Item = &str> {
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

impl Gate<'_> {
    fn names(&self) -> &Names {
        self.names.get_or_init(|| {
            let state = self.state();
            let mut all = Names::default();
            let thrown = state.trash.values().map(|one| &one.kept);
            for one in state.docs.values().chain(thrown) {
                let about = About::Doc(one.id);
                if let Some(title) = one.title.as_deref() {
                    all.titles.entry(lettered(title)).or_default().push(about);
                }
                all.marks.insert(one.file.to_lowercase(), about);
                all.marks.insert(one.id.to_string().to_lowercase(), about);
            }
            for one in state.tasks.values() {
                let about = About::Task(one.id);
                all.titles
                    .entry(lettered(&one.title))
                    .or_default()
                    .push(about);
                all.marks.insert(one.id.to_string().to_lowercase(), about);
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

    /// A name that something told goes by says nothing of what is hidden under the same one.
    pub(super) fn meant(&self, name: &str) -> Meant {
        let names = self.names();
        let file = plain(name).trim().to_lowercase();
        let file = file.strip_suffix(".md").unwrap_or(&file);
        let title = lettered(name);
        let bare = title
            .strip_suffix("md")
            .filter(|_| name.trim().ends_with(".md"));
        let titled = [Some(title.as_str()), bare].into_iter().flatten();
        let titled = titled.filter_map(|one| names.titles.get(one)).flatten();
        let mut all: Vec<About> = titled.chain(names.marks.get(file)).copied().collect();
        if all.is_empty() {
            return Meant::Nothing;
        }
        all.retain(|one| self.standing(*one) == Standing::Own);
        all.sort_unstable();
        all.dedup();
        match all.is_empty() {
            true => Meant::Away,
            false => Meant::Told(all),
        }
    }

    /// The things kept from agents that a text names by their id or their file.
    fn traced(&self, text: &str) -> Vec<About> {
        let text = plain(text).to_lowercase();
        let names = self.names();
        let mut all: Vec<About> = marks_in(&text)
            .filter_map(|one| {
                let about = *names.marks.get(one)?;
                let gone = match self.standing(about) {
                    Standing::Own => false,
                    Standing::Away => true,
                    // Their id is the address it is given; the name of the file is theirs.
                    Standing::Theirs => !one.eq_ignore_ascii_case(&about.id().to_string()),
                };
                gone.then_some(about)
            })
            .collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    fn title_named(&self, about: About) -> Option<&str> {
        let state = self.state();
        match about {
            About::Task(id) => state.tasks.get(&id).map(|one| one.title.as_str()),
            About::Doc(id) => {
                let thrown = || state.trash.get(&id).map(|one| &one.kept);
                state.docs.get(&id).or_else(thrown)?.title.as_deref()
            }
        }
    }

    /// Whether an address says where something kept from agents is, inside another or not.
    pub(super) fn names_what_is_away(&self, address: &str) -> bool {
        !self.traced(address).is_empty()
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

    fn addressed(&self, about: About) -> Option<String> {
        match about {
            About::Task(id) => self.task(id).map(task_at),
            About::Doc(id) => self.doc(id).map(|one| self.doc_at(one)),
        }
    }

    pub(super) fn out_of_sight(&self, text: &str) -> String {
        let told = labels::hidden(text, |target| self.seen(target), labels::unnamed);
        let told = labels::retitled(&told, |name| {
            (self.meant(name) == Meant::Away).then(|| OUT_OF_SIGHT.to_owned())
        });
        self.nothing_left(text, told)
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
        let told = labels::hidden(text, seen, str::to_owned);
        let told = labels::retitled(&told, |name| match self.meant(name) {
            Meant::Away => Some(OUT_OF_SIGHT.to_owned()),
            Meant::Told(all) => self.addressed(*all.first()?),
            Meant::Nothing => None,
        });
        self.nothing_left(text, told)
    }

    // However a link was written, a line that still says where it led, or its whole title, goes.
    fn nothing_left(&self, text: &str, told: String) -> String {
        let gone = self.traced(text);
        if gone.is_empty() {
            return told;
        }
        let titles = gone.iter().filter_map(|one| self.title_named(*one));
        // One word alone may be any other of the person's.
        let titles = titles.map(|one| words(&plain(one)));
        let titles: Vec<String> = titles.filter(|one| one.matches(' ').count() > 2).collect();
        let still = |line: &str| {
            let said = words(&plain(line));
            titles.iter().any(|one| said.contains(one.as_str())) || !self.traced(line).is_empty()
        };
        lines(&told)
            .map(|line| match still(line) {
                true => format!("{OUT_OF_SIGHT}{}", ends(line)),
                false => line.to_owned(),
            })
            .collect()
    }
}
