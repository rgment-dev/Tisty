//! What a text calls by a name the person keeps from agents, and what is told in its place.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

use unicode_normalization::UnicodeNormalization;

use super::About;
use super::gate::{Gate, task_at};
use super::labels::{self, OUT_OF_SIGHT, Sight, plain};
use crate::references::Aim;

/// In place of a title that does not say which of several things it means.
const SHARED: &str = "one of several with the same title";

/// How a thing stands to whoever is told: the person's own, another person's, or kept from agents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    Own,
    Theirs,
    Away,
}

#[derive(Default)]
pub(super) struct Names {
    /// By the title as it is written, then with its accents folded, then by its letters alone.
    titles: [HashMap<String, Vec<About>>; 3],
    /// By the id of each thing, and by the file of each document.
    marks: HashMap<String, About>,
    judged: RefCell<BTreeMap<About, Standing>>,
}

/// What a name written in a text may stand for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Meant {
    Told(Vec<About>),
    Away(Vec<About>),
    Nothing,
}

/// A title in each way it is looked for, from the closest to how it is written to the loosest.
fn keys(title: &str) -> [String; 3] {
    let title = plain(title).to_lowercase();
    let words: Vec<&str> = title.split_whitespace().collect();
    let written: String = words.join(" ").nfc().collect();
    let folded = crate::text::folded(&written);
    let letters = letters(&folded);
    let loose = match letters.is_empty() {
        true => folded.clone(),
        false => letters,
    };
    [written, folded, loose]
}

fn letters(text: &str) -> String {
    text.chars().filter(|one| one.is_alphanumeric()).collect()
}

/// A title to be looked for within a line.
enum Looked {
    Words(String),
    /// In a writing that puts no blanks between its words.
    Letters(String),
}

impl Looked {
    // One word alone, or two such letters, may be any other of the person's.
    fn of(title: &str) -> Option<Self> {
        let title = crate::text::folded(&plain(title));
        if title.chars().filter(|one| unspaced(*one)).count() > 2 {
            return Some(Self::Letters(letters(&title)));
        }
        let words = words(&title);
        (words.matches(' ').count() > 2).then_some(Self::Words(words))
    }
}

fn unspaced(one: char) -> bool {
    matches!(
        one as u32,
        0x0e00..=0x0eff
            | 0x1000..=0x11ff
            | 0x1780..=0x17ff
            | 0x3040..=0x30ff
            | 0x3400..=0x9fff
            | 0xac00..=0xd7af
            | 0x2_0000..=0x3_ffff
    )
}

fn words(folded: &str) -> String {
    let words = folded.split(|one: char| !one.is_alphanumeric());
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

impl Names {
    fn titled(&mut self, title: &str, about: About) {
        for (known, key) in self.titles.iter_mut().zip(keys(title)) {
            known.entry(key).or_default().push(about);
        }
    }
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
                    all.titled(title, about);
                }
                all.marks.insert(one.file.to_lowercase(), about);
                all.marks.insert(one.id.to_string().to_lowercase(), about);
            }
            for one in state.tasks.values() {
                let about = About::Task(one.id);
                all.titled(&one.title, about);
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

    /// A name that something told goes by says nothing of what is hidden under the same one. Of two titles that differ only
    /// in their marks or their accents, the one written that way is meant.
    pub(super) fn meant(&self, name: &str) -> Meant {
        let names = self.names();
        let file = plain(name).trim().to_lowercase();
        let file = file.strip_suffix(".md").unwrap_or(&file);
        if let Some(about) = names.marks.get(file) {
            return self.told_of(vec![*about]);
        }
        let bare = name.trim_end().strip_suffix(".md");
        let ways: Vec<[String; 3]> = [Some(name), bare].into_iter().flatten().map(keys).collect();
        for (nth, known) in names.titles.iter().enumerate() {
            let found = ways.iter().filter_map(|keys| known.get(&keys[nth]));
            let mut all: Vec<About> = found.flatten().copied().collect();
            all.sort_unstable();
            all.dedup();
            let loose = nth == names.titles.len() - 1;
            if loose {
                // The letters alone are too little to say what is meant, and enough to say what must not be.
                all.retain(|one| self.standing(*one) != Standing::Own);
            }
            if !all.is_empty() {
                return self.told_of(all);
            }
        }
        Meant::Nothing
    }

    fn told_of(&self, all: Vec<About>) -> Meant {
        let own = |one: &About| self.standing(*one) == Standing::Own;
        let (told, away): (Vec<About>, Vec<About>) = all.into_iter().partition(own);
        match told.is_empty() {
            true => Meant::Away(away),
            false => Meant::Told(told),
        }
    }

    /// What a link by title means: the first of what may be its title that names anything.
    fn first_meant(&self, named: &[&str]) -> Meant {
        let all = named.iter().map(|one| self.meant(one));
        all.into_iter()
            .find(|one| *one != Meant::Nothing)
            .unwrap_or(Meant::Nothing)
    }

    /// The one thing meant when several share a title: a link by title is written for documents.
    fn only(&self, all: &[About]) -> Option<About> {
        let mut docs = all.iter().filter(|one| matches!(one, About::Doc(_)));
        match (docs.next(), docs.next(), all) {
            (Some(one), None, _) | (None, _, [one]) => Some(*one),
            _ => None,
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
        let told = labels::retitled(&told, |named| {
            matches!(self.first_meant(named), Meant::Away(_)).then(|| OUT_OF_SIGHT.to_owned())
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
        let told = labels::retitled(&told, |named| match self.first_meant(named) {
            Meant::Away(_) => Some(OUT_OF_SIGHT.to_owned()),
            Meant::Told(all) => {
                let one = self.only(&all).and_then(|one| self.addressed(one));
                Some(one.unwrap_or_else(|| SHARED.to_owned()))
            }
            Meant::Nothing => None,
        });
        self.nothing_left(text, told)
    }

    // However a link was written, a line that still says where it led, or its whole title, goes.
    fn nothing_left(&self, text: &str, told: String) -> String {
        let mut gone = self.traced(text);
        for named in labels::titles_in(text) {
            if let Meant::Away(all) = self.first_meant(&named) {
                gone.extend(all);
            }
        }
        if gone.is_empty() {
            return told;
        }
        // A page says what its task is about.
        let state = self.state();
        let whole = gone.iter().filter_map(|one| match one {
            About::Doc(id) => state.of_a_task(state.docs.get(id)?).map(About::Task),
            About::Task(_) => None,
        });
        gone.extend(whole.collect::<Vec<About>>());
        gone.sort_unstable();
        gone.dedup();
        let titles = gone.iter().filter_map(|one| self.title_named(*one));
        let titles: Vec<Looked> = titles.filter_map(Looked::of).collect();
        let still = |line: &str| {
            let folded = crate::text::folded(&plain(line));
            let (words, letters) = (words(&folded), letters(&folded));
            let says = |one: &Looked| match one {
                Looked::Words(title) => words.contains(title.as_str()),
                Looked::Letters(title) => letters.contains(title.as_str()),
            };
            titles.iter().any(says) || !self.traced(line).is_empty()
        };
        lines(&told)
            .map(|line| match still(line) {
                true => format!("{OUT_OF_SIGHT}{}", ends(line)),
                false => line.to_owned(),
            })
            .collect()
    }
}
