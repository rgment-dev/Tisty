//! What to do with one document and one file. No disk and no clock, so every computer lands on the same answer.

use serde::{Deserialize, Serialize};

use super::Row;
use super::form::blank;
use crate::linked::printed;

/// Which of the two moved since they last said the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drift {
    Same,
    /// They say the same, and the book does not know it.
    Agreed,
    New,
    Doc,
    File {
        now: Vec<u8>,
    },
    Both {
        now: Vec<u8>,
    },
    Gone,
    /// It was there before Tisty ever wrote it, and says something else.
    Stranger {
        now: Vec<u8>,
    },
    /// The file reads as it did before the last write: a restored folder or a disk that lost it, not somebody's words.
    Older {
        now: Vec<u8>,
    },
}

/// `here` is the print of what the document would leave in the file.
pub fn weigh(base: Option<&Row>, here: &str, now: Option<Vec<u8>>) -> Drift {
    let (base, now) = match (base, now) {
        (None, None) => return Drift::New,
        (Some(_), None) => return Drift::Gone,
        (base, Some(now)) => (base, now),
    };
    let there = printed(&now);
    let Some(base) = base else {
        return match there == here {
            true => Drift::Agreed,
            false => Drift::Stranger { now },
        };
    };
    match (here == base.said, there == base.file) {
        (true, true) => Drift::Same,
        _ if here == there => Drift::Agreed,
        _ if base.apart => Drift::Both { now },
        (false, true) => Drift::Doc,
        _ if base.before.contains(&there) => Drift::Older { now },
        (true, false) => Drift::File { now },
        (false, false) => Drift::Both { now },
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ways {
    pub out: bool,
    pub back: bool,
}

impl Ways {
    pub(super) fn none(&self) -> bool {
        *self == Self::default()
    }

    pub(super) fn both(self, other: Self) -> Self {
        Self {
            out: self.out && other.out,
            back: self.back && other.back,
        }
    }

    pub(super) fn but(self, other: Self) -> Self {
        Self {
            out: self.out && !other.out,
            back: self.back && !other.back,
        }
    }

    /// What there is in each of these ways, and those that may go: one that lacks its yes stops no other.
    pub(super) fn let_go<T>(self, ask: impl Fn(Self) -> Result<T, Why>) -> Result<(T, Self), Why> {
        let out = Self {
            back: false,
            ..self
        };
        let back = Self { out: false, ..self };
        match ask(self) {
            Ok(there) => Ok((there, self)),
            Err(Why::Unagreed) if self.out && self.back => [out, back]
                .into_iter()
                .find_map(|ways| Some((ask(ways).ok()?, ways)))
                .ok_or(Why::Unagreed),
            Err(why) => Err(why),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Doc,
    File,
}

/// The person's yes to these very words on both sides: once either moves, it says yes to nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub keep: Side,
    pub here: String,
    /// What the file said, or `None` where there was none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub there: Option<String>,
    /// They were told that none of the files of its folder is there, as when a disk is away, and said to make it all the same.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub anew: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Case<'a> {
    pub ways: Ways,
    /// The person chose to be asked each time, or what is written gets run.
    pub asks: Ways,
    /// A program would run part of what is written as it reads it, whatever its folder is for.
    pub runs: bool,
    /// The document holds words of others that the person has not let out this way.
    pub others: bool,
    /// Its words were last the person's on another computer, and here they wait each time.
    pub elsewhere: bool,
    /// Its union never took it anywhere on this computer, and the first time waits.
    pub first: bool,
    /// The document leaves no word in the file.
    pub blank: bool,
    /// The print of what the file says now.
    pub seen: Option<&'a str>,
    pub answer: Option<&'a Answer>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Rest,
    /// Nothing to write anywhere: only the book moves.
    Note,
    Write,
    Bring,
    Weave,
    /// The document goes to another file now, and this one, as Tisty left it, was taken away with a copy kept.
    Leave,
    Wait(Why),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The document moved, and its way out is off.
    OnlyBack,
    /// The file moved, and its way back is off.
    OnlyOut,
    /// The document moved, and whoever keeps it may not write there any more.
    NotOut,
    /// The file moved, and whoever keeps it may not bring it any more.
    NotBack,
    Others,
    Asks,
    /// A new file has the name of what another document was made of, and may be no part of it.
    Alike,
    /// The document of a new file was told of by another computer, and is not here yet.
    Arriving,
    /// A program would run part of it as it reads it, and the person has to see which.
    Runs,
    Both,
    Gone,
    Stranger,
    Older,
    /// The file was left with no words: more often a write cut halfway than somebody's choice.
    Emptied,
    /// The document was left with no words, and would empty its file or make one with none.
    Blank,
    Elsewhere,
    /// Its union would take it out for the first time on this computer.
    First,
    /// Another document goes to the same file.
    Two,
    /// It holds a password or a key under a mark, which would take the place of the real one.
    Covered,
    /// The folder is not here: a disk away, not files thrown away.
    NoPlace,
    /// In the cloud and not brought down.
    Away,
    Linked,
    Secret,
    /// It would leave with a password or a key, and the person has not said whether it may.
    Keys,
    /// The file has marks over passwords already, which would be taken for those of its document.
    Marked,
    /// A mark would leave part of a password of the file in sight.
    Showing,
    TooBig,
    Unfit,
    /// Its plugin gave it no form it could take.
    Unshaped,
    /// The document may not say what the file says.
    Barred,
    /// Something wrote it while it was being looked at.
    Moving,
    Paused,
    /// The person put the document away, so its file stays as it was until they take it out.
    Archived,
    /// The document goes to another file now, and somebody wrote in this one since.
    Behind,
    /// Said by a later Tisty, in words this one does not know.
    Unread,
    /// The person has not said yes on this computer to what it says now.
    Unagreed,
    /// It names a script that is not approved on this computer, or is no longer as it was approved.
    Unapproved,
    /// Whoever set it is turned off, or is not on this computer.
    Off,
    /// What it says of itself makes no name for a file.
    Astray,
    /// The place leads somewhere else now, and the person has not chosen again.
    Moved,
    /// The person has not chosen a folder for the place on this computer.
    Unchosen,
    /// The person said that the place is not for this computer.
    NotHere,
    /// The system lets nobody into the place.
    Shut,
    /// The piece is more than once in its file, or another one that comes later takes its place.
    Repeated,
    /// It would touch what connects a program to an agent, or keep a whole file that does, and no yes allows it.
    Connects,
    Failed,
}

impl Why {
    /// Whether it waits for the person to say what is done with its passwords.
    pub const fn of_keys(self) -> bool {
        matches!(self, Self::Keys | Self::Marked | Self::Showing)
    }
}

pub fn decide(drift: &Drift, here: &str, case: &Case<'_>) -> Act {
    let first = case.first && case.ways.out;
    match drift {
        Drift::Same if !first => return Act::Rest,
        Drift::Agreed if !first => return Act::Note,
        _ => {}
    }
    let told = case
        .answer
        .filter(|one| one.here == here && one.there.as_deref() == case.seen);
    match told.map(|one| one.keep) {
        Some(_) if *drift == Drift::Same => return Act::Rest,
        Some(_) if *drift == Drift::Agreed => return Act::Note,
        Some(Side::Doc) if case.ways.out => return Act::Write,
        Some(Side::File) if case.ways.back && moved(drift) => return Act::Bring,
        _ => {}
    }
    match drift {
        Drift::New | Drift::Doc if !case.ways.out => Act::Wait(Why::OnlyBack),
        Drift::New | Drift::Doc if case.blank => Act::Wait(Why::Blank),
        Drift::New | Drift::Doc if case.others => Act::Wait(Why::Others),
        Drift::New | Drift::Doc if case.elsewhere => Act::Wait(Why::Elsewhere),
        Drift::New | Drift::Doc | Drift::Same | Drift::Agreed if first => Act::Wait(Why::First),
        Drift::New | Drift::Doc if case.runs => Act::Wait(Why::Runs),
        Drift::New | Drift::Doc if case.asks.out => Act::Wait(Why::Asks),
        Drift::New | Drift::Doc => Act::Write,
        Drift::File { .. } if !case.ways.back => Act::Wait(Why::OnlyOut),
        Drift::File { now } | Drift::Both { now } if wordless(now) => Act::Wait(Why::Emptied),
        Drift::File { .. } if case.asks.back => Act::Wait(Why::Asks),
        Drift::File { .. } => Act::Bring,
        Drift::Both { .. } if joins(case) => Act::Weave,
        Drift::Both { .. } => Act::Wait(Why::Both),
        Drift::Stranger { .. } => Act::Wait(Why::Stranger),
        Drift::Older { .. } => Act::Wait(Why::Older),
        Drift::Gone => Act::Wait(Why::Gone),
        Drift::Same => Act::Rest,
        Drift::Agreed => Act::Note,
    }
}

fn moved(drift: &Drift) -> bool {
    !matches!(drift, Drift::New | Drift::Doc | Drift::Gone)
}

// Joining writes both sides, so it needs all that each way needs on its own.
fn joins(case: &Case<'_>) -> bool {
    let free = case.asks.none()
        && !(case.runs || case.others || case.elsewhere || case.first || case.blank);
    case.ways.out && case.ways.back && free
}

fn wordless(now: &[u8]) -> bool {
    std::str::from_utf8(now).is_ok_and(blank)
}

#[cfg(test)]
#[path = "judge_test.rs"]
mod tests;
