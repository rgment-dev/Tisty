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
        (false, true) => Drift::Doc,
        _ if base.before.as_ref() == Some(&there) => Drift::Older { now },
        (true, false) => Drift::File { now },
        (false, false) => Drift::Both { now },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ways {
    pub out: bool,
    pub back: bool,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub there: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct Case<'a> {
    pub ways: Ways,
    /// The person chose to be asked each time, or what is written gets run.
    pub asks: bool,
    /// The document holds words of others that the person has not let out this way.
    pub others: bool,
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
    Others,
    Asks,
    Both,
    Gone,
    Stranger,
    Older,
    /// The file was left with no words: more often a write cut halfway than somebody's choice.
    Emptied,
    /// Another document goes to the same file.
    Two,
    /// The folder is not here: a disk away, not files thrown away.
    NoPlace,
    /// In the cloud and not brought down.
    Away,
    Linked,
    Secret,
    TooBig,
    Unfit,
    /// The document may not say what the file says.
    Barred,
    /// Something wrote it while it was being looked at.
    Moving,
    Paused,
    /// The document goes to another file now, and somebody wrote in this one since.
    Behind,
    /// Said by a later Tisty, in words this one does not know.
    Unread,
    /// The person has not said yes on this computer to what it says now.
    Unagreed,
    /// What it says of itself makes no name for a file.
    Astray,
    /// The place leads somewhere else now, and the person has not chosen again.
    Moved,
    Failed,
}

pub fn decide(drift: &Drift, here: &str, case: &Case<'_>) -> Act {
    let there = match drift {
        Drift::Same => return Act::Rest,
        Drift::Agreed => return Act::Note,
        Drift::File { now }
        | Drift::Both { now }
        | Drift::Stranger { now }
        | Drift::Older { now } => Some(printed(now)),
        Drift::New | Drift::Doc | Drift::Gone => None,
    };
    let told = case
        .answer
        .filter(|one| one.here == here && (there.is_none() || one.there == there));
    match told.map(|one| one.keep) {
        Some(Side::Doc) if case.ways.out => return Act::Write,
        Some(Side::File) if case.ways.back && there.is_some() => return Act::Bring,
        _ => {}
    }
    match drift {
        Drift::New | Drift::Doc if !case.ways.out => Act::Wait(Why::OnlyBack),
        Drift::New | Drift::Doc if case.others => Act::Wait(Why::Others),
        Drift::New | Drift::Doc if case.asks => Act::Wait(Why::Asks),
        Drift::New | Drift::Doc => Act::Write,
        Drift::File { .. } if !case.ways.back => Act::Wait(Why::OnlyOut),
        Drift::File { now } | Drift::Both { now } if wordless(now) => Act::Wait(Why::Emptied),
        Drift::File { .. } if case.asks => Act::Wait(Why::Asks),
        Drift::File { .. } => Act::Bring,
        Drift::Both { .. } if case.ways.out && case.ways.back && !case.others && !case.asks => {
            Act::Weave
        }
        Drift::Both { .. } => Act::Wait(Why::Both),
        Drift::Stranger { .. } => Act::Wait(Why::Stranger),
        Drift::Older { .. } => Act::Wait(Why::Older),
        Drift::Gone => Act::Wait(Why::Gone),
        Drift::Same | Drift::Agreed => Act::Rest,
    }
}

fn wordless(now: &[u8]) -> bool {
    std::str::from_utf8(now).is_ok_and(blank)
}

#[cfg(test)]
#[path = "judge_test.rs"]
mod tests;
