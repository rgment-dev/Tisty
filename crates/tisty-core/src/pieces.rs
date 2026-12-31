//! One piece of a file whose rest is somebody else's: found, put, changed and taken away with no other byte moved.
//! What Tisty did not put there is never changed nor taken, and nothing here knows whose file it is.

use std::ops::Range;
use std::path::Path;

use serde::{Deserialize, Serialize};

mod apart;
mod json;
mod plugs;
mod prose;
mod section;
mod settings;
mod tree;

pub use apart::{Apart, Back};
pub(crate) use json::texts;
pub use plugs::{Does, does, runs_in};
pub(crate) use plugs::{
    adds, declared, holds_settings, named as connects_by_name, new_in, said as connects_by_words,
};
use settings::Sheet;

const BOM: char = '\u{feff}';

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// What a key holds, in JSON.
    Key,
    /// In a file of words.
    Line,
    /// What goes under a heading, in Markdown.
    Section,
    /// One of a list, in JSON.
    Item,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Piece {
    pub kind: Kind,
    /// The way to the key or to the list, with dots, and in quotes a name that has one; the heading; or what the line starts
    /// with.
    pub at: String,
}

/// What Tisty left there, to know it again. It never writes a mark of its own in the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Left {
    pub said: String,
    /// `None` when it was there before Tisty, which then only takes note of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made: Option<Made>,
}

impl Left {
    /// What an earlier Tisty put there, before it kept what came with it. Only Tisty may say so: said of what the
    /// person wrote, it would be changed as if it were not theirs.
    pub fn earlier(said: impl Into<String>) -> Self {
        Self {
            said: said.into(),
            made: Some(Made::default()),
        }
    }
}

/// What came with a piece so it would fit, to undo it to the byte.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Made {
    lead: String,
    trail: String,
    /// What the three of them took the place of.
    old: String,
    /// How many names on the way to it were not there.
    levels: usize,
    alone: bool,
    /// How many names more on the way to it were made for others of Tisty that are gone.
    #[serde(default, skip_serializing_if = "none")]
    heir: usize,
}

fn none(many: &usize) -> bool {
    *many == 0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Against {
    /// It was there, and Tisty did not leave it.
    Foreign,
    Repeated,
    /// Another one that comes later takes its place.
    Covered,
    /// It takes the place of another one that comes before.
    Covers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Says {
    /// It is not there.
    Nothing,
    AsWords,
    AsLeft,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub said: Option<String>,
    pub says: Says,
    pub against: Option<Against>,
    /// Its list was there with nothing in it, as when somebody emptied it.
    pub bare: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unfit {
    /// Tisty cannot change that kind of piece in this kind of file.
    Format,
    At,
    /// The file is not what its name says.
    Unreadable,
    /// Something else is where the piece would go.
    Place,
    /// The words are not a piece of that kind.
    Words,
    /// It would touch what connects a program to an agent.
    Connects,
    /// Read back, the file would not say the same but for the piece.
    Drifts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    Unfit(Unfit),
    Against(Against),
    /// What Tisty left is not there any more, or not as it left it.
    Gone,
    Edited,
    /// It was there before Tisty.
    NotOurs,
}

impl From<Unfit> for Refused {
    fn from(why: Unfit) -> Self {
        Self::Unfit(why)
    }
}

fn takes(kind: Kind, file: &Path) -> bool {
    let ending = file.extension().and_then(|one| one.to_str());
    let ending = ending.unwrap_or_default().to_ascii_lowercase();
    let all: &[&str] = match kind {
        Kind::Key | Kind::Item => &["json", "jsonc", "code-workspace"],
        Kind::Line => &["md", "markdown", "mdc", "txt"],
        Kind::Section => &["md", "markdown", "mdc"],
    };
    all.contains(&ending.as_str())
}

/// Whether the file says nothing any more, not even a note.
pub(crate) fn wordless(file: &Path, text: &str) -> bool {
    let bare = text.trim_start_matches(BOM).trim();
    let hollow = || {
        let root = json::read(bare).and_then(|one| one.members().map(<[_]>::len));
        root == Some(0) && json::comments(bare).is_empty()
    };
    bare.is_empty() || takes(Kind::Key, file) && hollow()
}

#[derive(Debug, Clone)]
struct Hit {
    nth: usize,
    span: Range<usize>,
    as_left: bool,
    as_words: bool,
}

#[derive(Debug, Default)]
struct Seen {
    hits: Vec<Hit>,
    last_wins: bool,
    bare: bool,
}

struct Laid {
    text: String,
    said: String,
    made: Made,
}

impl Seen {
    fn told(&self, known: bool) -> (Option<&Hit>, Option<Against>) {
        let ours: Vec<&Hit> = match self.hits.iter().any(|one| one.as_left) {
            true => self.hits.iter().filter(|one| one.as_left).collect(),
            false => self.hits.iter().filter(|one| one.as_words).collect(),
        };
        match (ours.as_slice(), self.hits.as_slice()) {
            (_, []) => (None, None),
            ([], [one]) => (Some(one), (!known).then_some(Against::Foreign)),
            ([one], [_]) => (Some(one), None),
            ([one], [.., last]) if self.last_wins => match one.nth == last.nth {
                true => (Some(one), Some(Against::Covers)),
                false => (Some(one), Some(Against::Covered)),
            },
            _ => (None, Some(Against::Repeated)),
        }
    }
}

impl Piece {
    /// Whether a file of that name takes such a piece, whatever it says now.
    pub fn fits(&self, file: &Path) -> Result<(), Unfit> {
        if !takes(self.kind, file) {
            return Err(Unfit::Format);
        }
        let at = &self.at;
        if at.trim() != at || at.is_empty() || at.chars().any(char::is_control) {
            return Err(Unfit::At);
        }
        match self.kind {
            Kind::Section if !section::heading_fits(at) => Err(Unfit::At),
            Kind::Line | Kind::Section => Ok(()),
            Kind::Key | Kind::Item if plugs::on_the_way(file, &self.steps()?) => {
                Err(Unfit::Connects)
            }
            Kind::Key | Kind::Item => Ok(()),
        }
    }

    /// The same however its way is written.
    pub(crate) fn name(&self) -> String {
        match (self.kind, self.steps()) {
            (Kind::Key | Kind::Item, Ok(steps)) => serde_json::Value::from(steps).to_string(),
            (Kind::Section, _) => section::name(&self.at),
            _ => self.at.clone(),
        }
    }

    fn steps(&self) -> Result<Vec<String>, Unfit> {
        let (mut all, mut rest) = (Vec::new(), self.at.as_str());
        loop {
            let (step, after) = match rest.starts_with('"') {
                true => {
                    let ends = rest[1..]
                        .char_indices()
                        .scan(false, |held, (at, one)| {
                            let shuts = one == '"' && !*held;
                            *held = one == '\\' && !*held;
                            Some((at, shuts))
                        })
                        .find_map(|(at, shuts)| shuts.then_some(at + 2))
                        .ok_or(Unfit::At)?;
                    let step: String =
                        serde_json::from_str(&rest[..ends]).map_err(|_| Unfit::At)?;
                    (step, &rest[ends..])
                }
                false => {
                    let ends = rest.find('.').unwrap_or(rest.len());
                    (rest[..ends].to_owned(), &rest[ends..])
                }
            };
            if step.is_empty() {
                return Err(Unfit::At);
            }
            all.push(step);
            if after.is_empty() {
                return Ok(all);
            }
            rest = after.strip_prefix('.').ok_or(Unfit::At)?;
        }
    }

    /// The names that hold the piece, and its own when it is a key.
    fn way(&self) -> Result<(Vec<String>, Option<String>), Unfit> {
        let mut holder = self.steps()?;
        let name = match self.kind {
            Kind::Key => holder.pop(),
            Kind::Line | Kind::Section | Kind::Item => None,
        };
        Ok((holder, name))
    }

    fn worded(&self, words: &str) -> Result<String, Unfit> {
        match self.kind {
            Kind::Line => prose::a_line(words, &self.at),
            Kind::Section => section::words_of(words),
            Kind::Key | Kind::Item => {
                let words = words.trim();
                match json::read(words) {
                    Some(node) if plugs::within(&node) => Err(Unfit::Connects),
                    _ => Ok(words.to_owned()),
                }
            }
        }
    }

    fn seen(&self, text: &str, left: Option<&str>, words: Option<&str>) -> Result<Seen, Unfit> {
        match self.kind {
            Kind::Line => Ok(prose::lines_seen(text, &self.at, left, words)),
            Kind::Section => Ok(section::seen(text, &self.at, left, words)),
            Kind::Key | Kind::Item => Sheet::read(text, &self.way()?)?.seen(left, words),
        }
    }

    pub fn find(
        &self,
        file: &Path,
        text: &str,
        left: Option<&Left>,
        words: &str,
    ) -> Result<Found, Unfit> {
        self.fits(file)?;
        let words = self.worded(words)?;
        let left = left.map(|one| one.said.as_str());
        let seen = self.seen(text, left, Some(&words))?;
        let (hit, against) = seen.told(left.is_some());
        Ok(Found {
            said: hit.map(|one| text[one.span.clone()].to_owned()),
            says: match hit {
                None => Says::Nothing,
                Some(one) if one.as_words => Says::AsWords,
                Some(one) if one.as_left => Says::AsLeft,
                Some(_) => Says::Other,
            },
            against,
            bare: seen.bare,
        })
    }

    /// The file with the piece in it, and what to remember. One that already says so is not touched.
    pub fn put(
        &self,
        file: &Path,
        text: &str,
        left: Option<&Left>,
        words: &str,
    ) -> Result<(String, Left), Refused> {
        self.fits(file)?;
        let words = self.worded(words)?;
        let before = left.map(|one| one.said.as_str());
        let seen = self.seen(text, before, Some(&words))?;
        let (hit, against) = seen.told(left.is_some());
        if let Some(against @ (Against::Foreign | Against::Repeated)) = against {
            return Err(Refused::Against(against));
        }
        let (now, said, made) = match (hit, left) {
            (None, Some(_)) => return Err(Refused::Gone),
            (None, None) => {
                let laid = self.laid(text, &words)?;
                (laid.text, laid.said, Some(laid.made))
            }
            (Some(hit), left) if hit.as_words => {
                let said = text[hit.span.clone()].to_owned();
                // Tisty's own is gone, so one that says the same is somebody else's.
                let ours = left.filter(|_| hit.as_left);
                let made = ours.and_then(|one| one.made.clone());
                return Ok((text.to_owned(), Left { said, made }));
            }
            (Some(hit), Some(left)) if hit.as_left => {
                let made = left.made.clone().ok_or(Refused::NotOurs)?;
                let (now, said) = self.changed(text, hit, &words)?;
                (now, said, Some(made))
            }
            _ => return Err(Refused::Edited),
        };
        self.sound(text, &now)?;
        let again = self.seen(&now, Some(&said), Some(&words))?;
        let one = again.hits.iter().filter(|one| one.as_words).count() == 1;
        let put = Left { said, made };
        // Taken away again, it has to leave the very bytes that were there without it.
        let bare = match left {
            Some(left) => self.take(file, text, left)?,
            None => text.to_owned(),
        };
        match one && self.take(file, &now, &put).is_ok_and(|back| back == bare) {
            true => Ok((now, put)),
            false => Err(Unfit::Drifts.into()),
        }
    }

    /// The file without the piece Tisty put in it, as it was before when nobody wrote around it since.
    pub fn take(&self, file: &Path, text: &str, left: &Left) -> Result<String, Refused> {
        self.fits(file)?;
        let made = left.made.as_ref().ok_or(Refused::NotOurs)?;
        let seen = self.seen(text, Some(&left.said), None)?;
        let hit = match seen.told(true) {
            (_, Some(Against::Repeated)) => return Err(Refused::Against(Against::Repeated)),
            (Some(hit), _) if hit.as_left => hit,
            (Some(_), _) => return Err(Refused::Edited),
            (None, _) => return Err(Refused::Gone),
        };
        let now = match self.kind {
            Kind::Line => prose::line_taken(text, hit, made),
            Kind::Section => section::taken(text, &self.at, hit, made)?,
            Kind::Key | Kind::Item => Sheet::read(text, &self.way()?)?.take(hit, made)?,
        };
        self.sound(text, &now)?;
        Ok(now)
    }

    /// What another piece of Tisty made on the way to both is left for this one to undo, once that one is taken away.
    pub fn inherits(&self, left: &mut Left, gone: &Self, was: &Left) {
        let (Some(mine), Some(made)) = (&mut left.made, &was.made) else {
            return;
        };
        let settings = |kind| matches!(kind, Kind::Key | Kind::Item);
        if !settings(self.kind) || !settings(gone.kind) {
            return;
        }
        let (Ok((here, _)), Ok((there, _))) = (self.way(), gone.way()) else {
            return;
        };
        let shared = here.iter().zip(&there).take_while(|(a, b)| a == b).count();
        let first = there.len().saturating_sub(made.levels + made.heir);
        // A name of the person between what both share and this one stays, and all above it with it.
        if shared > first && here.len() - shared <= mine.levels + mine.heir {
            let all = here.len() - first;
            mine.heir = mine.heir.max(all.saturating_sub(mine.levels));
        }
    }

    fn laid(&self, text: &str, words: &str) -> Result<Laid, Unfit> {
        match self.kind {
            Kind::Line => Ok(prose::line_put(text, words)),
            Kind::Section => section::put(text, &self.at, words),
            Kind::Key | Kind::Item => Sheet::read(text, &self.way()?)?.put(words),
        }
    }

    fn changed(&self, text: &str, hit: &Hit, words: &str) -> Result<(String, String), Unfit> {
        match self.kind {
            Kind::Line => {
                let (head, tail) = (&text[..hit.span.start], &text[hit.span.end..]);
                Ok((format!("{head}{words}{tail}"), words.to_owned()))
            }
            Kind::Section => section::changed(text, &self.at, hit, words),
            Kind::Key | Kind::Item => Sheet::read(text, &self.way()?)?.change(hit, words),
        }
    }

    fn sound(&self, was: &str, now: &str) -> Result<(), Unfit> {
        // What some programs read before the words, which no piece of a text may change.
        if matches!(self.kind, Kind::Line | Kind::Section) {
            let same = prose::header(was).trim_end() == prose::header(now).trim_end();
            return same.then_some(()).ok_or(Unfit::Place);
        }
        // Whoever reads a file with no comments may not know how to read one, and would lose all of it.
        match json::plain(was) && !json::plain(now) {
            true => Err(Unfit::Words),
            false => Ok(()),
        }
    }
}

fn newline(text: &str) -> &'static str {
    match text.contains("\r\n") {
        true => "\r\n",
        false => "\n",
    }
}

#[cfg(test)]
#[path = "pieces_test.rs"]
mod tests;
