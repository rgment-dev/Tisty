use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use jiff::Timestamp;
use ulid::Ulid;

use super::Card;
use crate::event::{DeviceId, DraftId, Thing, Whose};
use crate::model::DocId;
use crate::state::State;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Change,
    New,
    /// Both sides of something kept alike changed.
    Clash,
    /// Something is about to leave Tisty.
    Leaving,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum By {
    Plugin(Whose),
    /// One that was removed, by the id it had.
    Removed(String),
    Agent {
        on: DeviceId,
        via: Option<String>,
    },
    Outside,
}

/// Names one thing that waits, whoever keeps it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Name {
    Proposed(Ulid),
    /// A call that waits, not words.
    Called(Ulid),
    AgentChange(DocId),
    AgentDraft(DraftId),
    Other(String),
}

const PROPOSED: &str = "p-";
const CALLED: &str = "a-";
const AGENT_CHANGE: &str = "c-";
const AGENT_DRAFT: &str = "d-";
const OTHER: &str = "o-";

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Proposed(id) => write!(f, "{PROPOSED}{id}"),
            Self::Called(id) => write!(f, "{CALLED}{id}"),
            Self::AgentChange(id) => write!(f, "{AGENT_CHANGE}{id}"),
            Self::AgentDraft(id) => write!(f, "{AGENT_DRAFT}{id}"),
            Self::Other(said) => write!(f, "{OTHER}{said}"),
        }
    }
}

impl FromStr for Name {
    type Err = ();

    fn from_str(said: &str) -> Result<Self, ()> {
        let ulid = |said: &str| Ulid::from_string(said).map_err(|_| ());
        if let Some(id) = said.strip_prefix(PROPOSED) {
            return ulid(id).map(Self::Proposed);
        }
        if let Some(id) = said.strip_prefix(CALLED) {
            return ulid(id).map(Self::Called);
        }
        if let Some(id) = said.strip_prefix(AGENT_CHANGE) {
            return ulid(id).map(Self::AgentChange);
        }
        if let Some(id) = said.strip_prefix(AGENT_DRAFT) {
            return ulid(id).map(Self::AgentDraft);
        }
        match said.strip_prefix(OTHER) {
            Some(other) if !other.is_empty() => Ok(Self::Other(other.to_string())),
            _ => Err(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waits {
    pub name: Name,
    pub kind: Kind,
    pub of: Option<Thing>,
    pub by: By,
    pub at: Timestamp,
    /// Names the words that wait.
    pub print: String,
    pub title: String,
    pub why: Option<String>,
}

impl From<Card> for Waits {
    fn from(card: Card) -> Self {
        Self {
            name: Name::Proposed(card.id),
            kind: match card.base {
                Some(_) => Kind::Change,
                None => Kind::New,
            },
            of: card.of,
            by: match card.left {
                true => By::Removed(card.by.plugin),
                false => By::Plugin(card.by),
            },
            at: card.at,
            print: card.print,
            title: card.title,
            why: card.why,
        }
    }
}

/// What agents left through their own door, which keeps it in the log. A draft waits only on the computer whose agent
/// made it.
pub fn of_agents(state: &State, here: &DeviceId) -> Vec<Waits> {
    let by = |on: &DeviceId, via: &Option<String>| By::Agent {
        on: on.clone(),
        via: via.clone(),
    };
    let changes = state.proposals.iter().map(|(id, one)| Waits {
        name: Name::AgentChange(*id),
        kind: Kind::Change,
        of: Some(Thing::Doc(*id)),
        by: by(&one.by, &one.via),
        at: one.at,
        print: one.print.clone(),
        title: super::title_of(&one.body),
        why: None,
    });
    let offered = |one: &crate::model::Drafted| {
        one.made.computer == *here && state.hosts.get(&one.by) == Some(here)
    };
    let drafts = state
        .drafts
        .iter()
        .filter(|(_, one)| offered(one))
        .map(|(id, one)| Waits {
            name: Name::AgentDraft(*id),
            kind: Kind::New,
            of: None,
            by: by(&one.by, &one.via),
            at: one.at,
            print: one.print.clone(),
            title: one.made.name.clone(),
            why: None,
        });
    changes.chain(drafts).collect()
}

/// Where the page that follows begins, which holds even when what it names was decided meanwhile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct After {
    at: Timestamp,
    name: Name,
}

impl fmt::Display for After {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.at.as_nanosecond(), self.name)
    }
}

impl FromStr for After {
    type Err = ();

    fn from_str(said: &str) -> Result<Self, ()> {
        let (at, name) = said.split_once('/').ok_or(())?;
        let at = at.parse::<i128>().map_err(|_| ())?;
        Ok(Self {
            at: Timestamp::from_nanosecond(at).map_err(|_| ())?,
            name: name.parse()?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub waits: Vec<Waits>,
    pub next: Option<After>,
}

fn newest(a: (Timestamp, &Name), b: (Timestamp, &Name)) -> Ordering {
    b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1))
}

/// The newest first. What the asker may not see is taken out before anything is counted or cut into pages.
pub fn listed(
    state: &State,
    all: impl IntoIterator<Item = Waits>,
    may_see: impl Fn(&Waits) -> bool,
    after: Option<&After>,
    most: usize,
) -> Page {
    let stands = |one: &Waits| one.of.as_ref().is_none_or(|of| state.thing_stands(of));
    let past = |one: &Waits| {
        after.is_none_or(|last| newest((last.at, &last.name), (one.at, &one.name)).is_lt())
    };
    let mut waits: Vec<Waits> = all
        .into_iter()
        .filter(|one| past(one) && stands(one) && may_see(one))
        .collect();
    waits.sort_by(|a, b| newest((a.at, &a.name), (b.at, &b.name)));
    let most = most.max(1);
    let more = waits.len() > most;
    waits.truncate(most);
    let next = waits.last().filter(|_| more).map(|last| After {
        at: last.at,
        name: last.name.clone(),
    });
    Page { waits, next }
}
