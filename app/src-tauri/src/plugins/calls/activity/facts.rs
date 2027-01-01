use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use tisty_core::api::mcp::hook_meter;
use tisty_core::api::mcp::hook_runs::Call as Run;
use tisty_core::api::mcp::skill_runs::{By, SkillRun};
use tisty_plugin::calls::activity::{ActivityNote, Deed, DeedKind, RunVersion, ScorePart};
use tisty_plugin::calls::things::{MadeBy, Maker};

use super::weighed;
use crate::plugins::kept::hands::hand_named;

const KINDS: [Maker; 4] = [Maker::Person, Maker::Agent, Maker::Plugin, Maker::Outside];

/// One thing that happened, and whether it did not end well. A month may hold half a million, so it is put into words only if it is told.
pub(super) struct Fact<'a> {
    pub(super) at: Timestamp,
    pub(super) kind: DeedKind,
    pub(super) by: Hand<'a>,
    pub(super) version: Option<String>,
    pub(super) run: Option<Run<'a>>,
    pub(super) failed: bool,
}

#[derive(Clone)]
pub(super) enum Hand<'a> {
    Of(MadeBy),
    /// An agent, by the word it calls itself.
    Agent(&'a str),
    Outside,
}

/// What one kind of thing has to tell. What it says nothing of stays empty, and what is not known stays `None`.
#[derive(Default)]
pub(super) struct Facts<'a> {
    pub(super) all: Vec<Fact<'a>>,
    /// Since when its changes are known, and its reads and its runs.
    pub(super) changed: Option<Timestamp>,
    pub(super) read: Option<Timestamp>,
    pub(super) ran: Option<Timestamp>,
    /// Whether every run says if it stopped what called it.
    pub(super) stops: bool,
    /// When it took another name: how much it was read that day is not known.
    pub(super) turned: Vec<Timestamp>,
    pub(super) unseen: Vec<String>,
    pub(super) words: BTreeMap<Date, u32>,
    pub(super) now: Vec<MadeBy>,
    pub(super) notes: Vec<ActivityNote>,
    pub(super) score: Option<u8>,
    pub(super) parts: Vec<ScorePart>,
    pub(super) versions: Vec<RunVersion>,
}

impl<'a> Fact<'a> {
    pub(super) fn of(at: Timestamp, kind: DeedKind, by: Hand<'a>) -> Self {
        Self {
            at,
            kind,
            by,
            version: None,
            run: None,
            failed: false,
        }
    }

    pub(super) fn took(&self) -> Option<u64> {
        self.run.and_then(hook_meter::took)
    }

    /// A script says it only where its author wrote what to answer: by its code alone nobody knows.
    pub(super) fn stopped(&self) -> Option<bool> {
        let run = self.run?;
        match self.by {
            Hand::Agent(_) => Some(hook_meter::acted(run)),
            _ => run.acted(),
        }
    }

    pub(super) fn deed(&self) -> Deed {
        Deed {
            kind: self.kind,
            at: self.at.to_string(),
            by: self.by.named(),
            version: self.version.clone(),
            ended: self.run.map(|run| weighed::end_of(run.outcome())),
            code: self.run.and_then(Run::code),
            took_ms: self.took(),
            about: self.run.and_then(Run::tool).map(str::to_owned),
            stopped: self.stopped(),
        }
    }
}

impl Hand<'_> {
    pub(super) fn named(&self) -> MadeBy {
        match self {
            Self::Of(by) => by.clone(),
            Self::Agent(word) => MadeBy {
                kind: Maker::Agent,
                name: Some(hand_named(word)),
            },
            Self::Outside => outside(),
        }
    }

    /// The same for every deed of one hand.
    pub(super) fn key(&self) -> (Option<usize>, Option<&str>) {
        let at = |kind| KINDS.iter().position(|one| *one == kind);
        match self {
            Self::Of(by) => (at(by.kind), by.name.as_deref()),
            Self::Agent(word) => (at(Maker::Agent), Some(word)),
            Self::Outside => (at(Maker::Outside), None),
        }
    }
}

pub(super) fn told_from(since: Option<Timestamp>, at: Timestamp) -> bool {
    since.is_some_and(|since| at >= since)
}

pub(super) fn person() -> MadeBy {
    MadeBy {
        kind: Maker::Person,
        name: None,
    }
}

pub(super) fn outside() -> MadeBy {
    MadeBy {
        kind: Maker::Outside,
        name: None,
    }
}

pub(super) fn ran<'a>(run: Run<'a>, by: Hand<'a>, failed: bool) -> Fact<'a> {
    Fact {
        run: Some(run),
        failed,
        ..Fact::of(run.at(), DeedKind::Ran, by)
    }
}

pub(super) fn read_by<'a>(run: &SkillRun) -> Fact<'a> {
    let by = match run.by {
        By::Person => person(),
        By::Agent => MadeBy {
            kind: Maker::Agent,
            name: Some(hand_named(&run.agent)),
        },
    };
    Fact::of(run.at, DeedKind::Read, Hand::Of(by))
}
