use std::collections::{HashMap, VecDeque};

use crate::acp::Command;

/// What a conversation holds at once. Past it the oldest pieces go.
pub const HELD_AT_MOST: usize = 8 * 1024 * 1024;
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

impl Kind {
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub id: u64,
    /// When it last changed, on the clock of its conversation.
    pub changed: u64,
    pub kind: Kind,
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
}

impl Log {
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

    pub(crate) fn add(&mut self, kind: Kind) -> u64 {
        self.last += 1;
        let id = self.last;
        self.clock += 1;
        self.weight += kind.weight();
        self.pieces.push_back(Piece {
            id,
            changed: self.clock,
            kind,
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

    /// Goes on with the last piece when it is of the same voice, and starts another when it is not, or is asked to.
    pub(crate) fn go_on(&mut self, said: &str, anew: bool, voice: fn(String) -> Kind) {
        let text = |kind: &Kind| match kind {
            Kind::Earlier(text) | Kind::Said(text) | Kind::Thought(text) => Some(text.len()),
            _ => None,
        };
        let same = self.pieces.back().filter(|last| {
            !anew
                && std::mem::discriminant(&last.kind)
                    == std::mem::discriminant(&voice(String::new()))
                && text(&last.kind).is_some_and(|long| long + said.len() <= TEXT_AT_MOST)
        });
        match same.map(|last| last.id) {
            Some(id) => self.change(id, |kind| {
                if let Kind::Earlier(text) | Kind::Said(text) | Kind::Thought(text) = kind {
                    text.push_str(said);
                }
            }),
            None => {
                let mut left = said;
                while left.len() > TEXT_AT_MOST {
                    let (one, rest) = left.split_at(left.floor_char_boundary(TEXT_AT_MOST));
                    self.add(voice(one.to_owned()));
                    left = rest;
                }
                self.add(voice(left.to_owned()));
            }
        }
    }

    pub(crate) fn unfinished_failed(&mut self) {
        let open = |one: &&Piece| matches!(&one.kind, Kind::Did(tool) if matches!(tool.step, Step::Pending | Step::Running));
        let open: Vec<u64> = self.pieces.iter().filter(open).map(|one| one.id).collect();
        for id in open {
            self.change(id, |kind| {
                if let Kind::Did(tool) = kind {
                    tool.step = Step::Failed;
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
