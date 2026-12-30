use std::collections::{BTreeSet, HashMap, VecDeque};

use crate::acp::Command;

/// What a conversation holds at once. Past it the oldest pieces go.
pub const HELD_AT_MOST: usize = 8 * 1024 * 1024;
/// Longer than any key that takes many lines.
const BEFORE_AT_MOST: usize = 64 * 1024;
/// One text goes on in a piece of its own past this, so the oldest of a long one can go too.
pub const TEXT_AT_MOST: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    Person,
    Plugin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Does {
    Read,
    Change,
    Delete,
    Move,
    Run,
    Search,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Pending,
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diff {
    pub path: String,
    pub was: Option<String>,
    pub now: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tool {
    pub title: String,
    pub does: Does,
    pub step: Step,
    pub paths: Vec<String>,
    pub diffs: Vec<Diff>,
    pub output: Option<String>,
    /// Whether some of what it brought was too long to keep.
    pub cut: bool,
    /// Whether it was left there with no word from the agent of how it ended.
    pub unended: bool,
    /// What it is about, to know what to cover in it. Nobody is shown it from here.
    pub about: About,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub text: String,
    pub step: Step,
}

/// What Tisty tells of the conversation. The words are for whoever shows it, in the person's language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    AsksNoMore,
    Compacted,
    CutShort,
    Declined,
    Failed,
    OldestGone,
    SignedOut,
    Stopped,
    /// In the agent's own words.
    Told(String),
}

/// What went with a message, all but the picture itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Attached {
    Text(String),
    Picture,
    File { name: String, uri: String },
}

impl Attached {
    fn weight(&self) -> usize {
        LEAST
            + match self {
                Self::Text(text) => text.len(),
                Self::Picture => 0,
                Self::File { name, uri } => name.len() + uri.len(),
            }
    }
}

// What the smallest thing takes, so many of nothing are not free.
const LEAST: usize = 128;
const NAMES_AT_MOST: usize = 256;
const LONGEST_NAME: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Sent {
        text: String,
        by: By,
        beside: Vec<Attached>,
    },
    /// What was sent on an earlier day, as the agent says it again. It does not say whether the person or a plugin sent it.
    Earlier(String),
    Said(String),
    Thought(String),
    Did(Tool),
    Plan(Vec<Planned>),
    /// The commands the agent takes by their name.
    Offers(Vec<Command>),
    Usage {
        used: u64,
        size: u64,
    },
    Notice(Notice),
    Unknown,
}

fn last_lines(whole: &str) -> String {
    let from = whole.ceil_char_boundary(whole.len().saturating_sub(BEFORE_AT_MOST));
    whole[from..].to_owned()
}

/// The names a call was given that may be of files of variables, all of them since it began.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct About {
    names: BTreeSet<String>,
    /// Whether what was said of it before is gone.
    lost: bool,
}

impl About {
    pub(crate) fn note(&mut self, name: &str) {
        let mut parts = name.as_bytes().windows(4);
        let may = parts.any(|part| part.eq_ignore_ascii_case(b".env"));
        if may && self.names.len() < NAMES_AT_MOST && !self.names.contains(name) {
            // The end is what tells of which kind it is.
            let from = name.len().saturating_sub(LONGEST_NAME);
            self.names
                .insert(name[name.ceil_char_boundary(from)..].to_owned());
        }
    }

    pub(crate) fn lose(&mut self) {
        self.lost = true;
    }

    /// Whether nobody knows all it is about: its beginning is gone, or there were more names than are kept.
    pub fn unsure(&self) -> bool {
        self.lost || self.names.len() >= NAMES_AT_MOST
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(String::as_str)
    }

    fn weight(&self) -> usize {
        self.names().map(|one| LEAST + one.len()).sum()
    }
}

/// What may be the name of a file, wherever it is in a command or a sentence.
pub fn names(text: &str) -> impl Iterator<Item = &str> {
    let ends = |one: char| !one.is_alphanumeric() && !matches!(one, '.' | '-' | '_');
    text.split(ends).map(|one| one.trim_end_matches('.'))
}

/// What of it is whole lines.
pub fn whole_lines(text: &str) -> &str {
    &text[..text.rfind('\n').map_or(0, |at| at + 1)]
}

impl Kind {
    fn is_of(&self, voice: fn(String) -> Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(&voice(String::new()))
    }

    fn words(&self) -> Option<&str> {
        match self {
            Self::Earlier(text) | Self::Said(text) | Self::Thought(text) => Some(text),
            _ => None,
        }
    }

    fn goes_on(&mut self, said: &str) {
        if let Self::Earlier(text) | Self::Said(text) | Self::Thought(text) = self {
            text.push_str(said);
        }
    }

    fn keeps(&mut self, much: usize) {
        if let Self::Earlier(text) | Self::Said(text) | Self::Thought(text) = self {
            text.truncate(much);
        }
    }

    pub fn weight(&self) -> usize {
        let held = match self {
            Self::Sent { text, beside, .. } => {
                text.len() + beside.iter().map(Attached::weight).sum::<usize>()
            }
            Self::Earlier(text) | Self::Said(text) | Self::Thought(text) => text.len(),
            Self::Did(tool) => {
                let diffs = tool.diffs.iter();
                let diffs = diffs.map(|one| {
                    LEAST + one.path.len() + one.now.len() + one.was.as_ref().map_or(0, String::len)
                });
                tool.title.len()
                    + tool.about.weight()
                    + tool.output.as_ref().map_or(0, String::len)
                    + tool
                        .paths
                        .iter()
                        .map(|one| LEAST + one.len())
                        .sum::<usize>()
                    + diffs.sum::<usize>()
            }
            Self::Plan(steps) => steps.iter().map(|one| LEAST + one.text.len()).sum(),
            Self::Offers(all) => {
                let each = all
                    .iter()
                    .map(|one| LEAST + one.name.len() + one.text.len());
                each.sum()
            }
            Self::Notice(Notice::Told(text)) => text.len(),
            Self::Usage { .. } | Self::Notice(_) | Self::Unknown => 0,
        };
        LEAST + held
    }
}

/// How far the words of a piece go. Those that end midway may end in half a password, which reads as any other word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Whole,
    /// It is still being said.
    Open,
    /// It ends there, and more was to come.
    Cut,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub id: u64,
    /// When it last changed, on the clock of its conversation.
    pub changed: u64,
    pub kind: Kind,
    pub end: End,
    /// Whether it goes on with a line that began in the one before.
    pub starts_midway: bool,
    /// The last of the one it goes on with, up to where it begins, for a password may open there.
    pub before: String,
}

/// What was said, in order, held only while the conversation is open.
#[derive(Debug, Default)]
pub struct Log {
    pieces: VecDeque<Piece>,
    named: HashMap<String, u64>,
    clock: u64,
    last: u64,
    weight: usize,
    /// The last piece that said the oldest are gone, told again once it is one of them.
    gone: Option<u64>,
    /// The piece whose words are still coming.
    speaking: Option<u64>,
    cut: bool,
    /// Whether it was told to stop, so whatever ends now may end anywhere.
    stopping: bool,
}

impl Log {
    /// `cut`: whether something was left midway in what the agent is to say again.
    pub(crate) fn of(cut: bool) -> Self {
        Self {
            cut,
            ..Self::default()
        }
    }

    pub(crate) fn stops(&mut self, stopping: bool) {
        self.stopping = stopping;
        self.cut |= stopping;
    }

    pub fn pieces(&self) -> impl Iterator<Item = &Piece> {
        self.pieces.iter()
    }

    pub fn clock(&self) -> u64 {
        self.clock
    }

    /// What is new or changed since then.
    pub fn since(&self, then: u64) -> impl Iterator<Item = &Piece> {
        self.pieces.iter().filter(move |one| one.changed > then)
    }

    pub(crate) fn is_speaking(&self) -> bool {
        self.speaking.is_some()
    }

    /// Whether any of its words ever ended midway.
    pub fn was_cut(&self) -> bool {
        self.cut || self.speaking.is_some()
    }

    /// What was being said is over, and whether it was said to its end.
    pub(crate) fn said_all(&mut self, whole: bool) {
        let whole = whole && !self.stopping;
        let Some(id) = self.speaking.take() else {
            return;
        };
        self.cut |= !whole;
        self.ends(id, if whole { End::Whole } else { End::Cut });
    }

    fn ends(&mut self, id: u64, end: End) {
        self.change(id, |_| {});
        if let Some(at) = self.at(id) {
            self.pieces[at].end = end;
        }
    }

    /// Any of it may have been left midway on the day it was said, and nothing tells which.
    pub(crate) fn doubted(&mut self) {
        self.cut = true;
        for one in &mut self.pieces {
            match &mut one.kind {
                Kind::Said(_) | Kind::Thought(_) => one.end = End::Cut,
                Kind::Did(tool) => tool.unended = true,
                _ => {}
            }
        }
    }

    fn at(&self, id: u64) -> Option<usize> {
        self.pieces.binary_search_by_key(&id, |one| one.id).ok()
    }

    pub(crate) fn add(&mut self, kind: Kind) -> u64 {
        // What the agent tells of itself comes in the middle of its words, and does not end them.
        match kind {
            Kind::Did(_) => self.said_all(true),
            Kind::Sent { .. } => self.said_all(false),
            _ => {}
        }
        self.last += 1;
        let id = self.last;
        self.clock += 1;
        self.weight += kind.weight();
        self.pieces.push_back(Piece {
            id,
            changed: self.clock,
            kind,
            end: End::Whole,
            starts_midway: false,
            before: String::new(),
        });
        self.lighten();
        id
    }

    /// The piece the agent calls by that name, made anew when there is none.
    pub(crate) fn named(&mut self, name: &str, make: impl FnOnce() -> Kind) -> u64 {
        if let Some(piece) = self.called(name) {
            return piece.id;
        }
        let id = self.add(make());
        self.named.insert(name.to_owned(), id);
        id
    }

    pub(crate) fn called(&self, name: &str) -> Option<&Piece> {
        let id = self.named.get(name)?;
        let at = self.pieces.binary_search_by_key(id, |one| one.id).ok()?;
        self.pieces.get(at)
    }

    pub(crate) fn change(&mut self, id: u64, with: impl FnOnce(&mut Kind)) {
        let Ok(at) = self.pieces.binary_search_by_key(&id, |one| one.id) else {
            return;
        };
        let Some(piece) = self.pieces.get_mut(at) else {
            return;
        };
        let was = piece.kind.weight();
        with(&mut piece.kind);
        self.clock += 1;
        piece.changed = self.clock;
        self.weight = self.weight.saturating_sub(was) + piece.kind.weight();
        self.lighten();
    }

    /// Goes on with what is being said when it is of the same voice, and starts another when it is not, or is asked to.
    pub(crate) fn go_on(&mut self, said: &str, anew: bool, voice: fn(String) -> Kind) {
        let mut left = said.to_owned();
        let mut midway = false;
        let mut before = String::new();
        let speaking = self.speaking.map(|id| (id, self.at(id)));
        match speaking {
            Some((_, None)) => midway = !anew,
            Some((id, Some(at))) if !anew && self.pieces[at].kind.is_of(voice) => {
                let words = self.pieces[at].kind.words().unwrap_or_default();
                if words.len() + said.len() <= TEXT_AT_MOST {
                    return self.change(id, |kind| kind.goes_on(said));
                }
                // The next begins where a line does, so no word is in two halves.
                let whole = whole_lines(words).len();
                midway = whole == 0;
                // What opens in a line with no end yet is still open in the next.
                let said = if midway { words } else { &words[..whole] };
                before = last_lines(&[&self.pieces[at].before, said].concat());
                if !midway {
                    left.insert_str(0, &words[whole..]);
                    self.change(id, |kind| kind.keeps(whole));
                }
            }
            _ => {}
        }
        self.said_all(!midway);
        while left.len() > TEXT_AT_MOST {
            let most = left.floor_char_boundary(TEXT_AT_MOST);
            let whole = whole_lines(&left[..most]).len();
            let rest = left.split_off(if whole == 0 { most } else { whole });
            let words = std::mem::replace(&mut left, rest);
            let next = last_lines(&[before.as_str(), &words].concat());
            let after = std::mem::replace(&mut before, next);
            let id = self.add(voice(words));
            self.begins(
                id,
                midway,
                if whole == 0 { End::Cut } else { End::Whole },
                after,
            );
            midway = whole == 0;
        }
        let id = self.add(voice(left));
        self.begins(id, midway, End::Open, before);
        self.speaking = Some(id);
    }

    fn begins(&mut self, id: u64, midway: bool, end: End, before: String) {
        if let Some(at) = self.at(id) {
            self.pieces[at].before = before;
            self.pieces[at].starts_midway = midway;
            self.pieces[at].end = end;
        }
    }

    pub(crate) fn unfinished_failed(&mut self) {
        let open = |one: &&Piece| matches!(&one.kind, Kind::Did(tool) if matches!(tool.step, Step::Pending | Step::Running));
        let open: Vec<u64> = self.pieces.iter().filter(open).map(|one| one.id).collect();
        self.cut |= !open.is_empty();
        for id in open {
            self.change(id, |kind| {
                if let Kind::Did(tool) = kind {
                    tool.step = Step::Failed;
                    tool.unended = true;
                }
            });
        }
    }

    fn lighten(&mut self) {
        let mut dropped = false;
        while self.weight > HELD_AT_MOST && self.pieces.len() > 1 {
            if let Some(oldest) = self.pieces.pop_front() {
                self.weight = self.weight.saturating_sub(oldest.kind.weight());
                dropped = true;
            }
        }
        // Swept now and then and not each time: a name whose piece is gone finds none.
        if dropped && self.named.len() > 2 * self.pieces.len() + 64 {
            let first = self.pieces.front().map_or(0, |one| one.id);
            self.named.retain(|_, id| *id >= first);
        }
        let first = self.pieces.front().map_or(0, |one| one.id);
        if dropped && self.gone.is_none_or(|told| told < first) {
            self.gone = Some(self.last + 1);
            self.add(Kind::Notice(Notice::OldestGone));
        }
    }
}

#[cfg(test)]
#[path = "pieces_test.rs"]
mod tests;
