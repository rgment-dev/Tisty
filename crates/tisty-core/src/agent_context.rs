//! What an agent is told of a document or a task before it reads anything else: the memory of what was noted about it, an
//! index of what it leads to, and its own words. Read from what is noted in Tisty and nothing else, by fixed rules.
//!
//! What the person hides, the diary and what asks before it opens are kept from agents, in four rules:
//! a. The memory and the index have a line only for what may be told, and read the same with and without the rest.
//! b. A link or an address of Tisty's is told only when it leads to something that may be told.
//! c. The id and the file of what is kept from agents are nowhere in what is told, not even inside another word.
//! d. What the person wrote in their own words in something that may be told is told as they wrote it, whatever it names.
//!
//! What reads as a secret is told under a mark. What another person wrote goes with whose it is and where it stands, and
//! never in the memory or the index with its words.

use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::event::{AgentLeft, DeviceId, Op, Thing};
use crate::model::{DocId, Kept, Task, TaskId};
use crate::paths::Paths;
use crate::state::State;

mod found;
mod gate;
mod index;
mod labels;
mod memory;
mod names;
mod secrets;
mod words;

use gate::Gate;

pub const MEMORY_AT_MOST: usize = 6_000;
pub const INDEX_AT_MOST: usize = 6_000;
pub const WORDS_AT_MOST: usize = 40_000;
pub const START_HERE_AT_MOST: usize = 300;
pub const COMPACTED_AT_MOST: usize = 1_200;

/// Past any count a reading reaches, so a mark kept with what an agent left is never given again to something else.
const LEFT_MARKS: usize = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum About {
    Task(TaskId),
    Doc(DocId),
}

impl About {
    fn id(self) -> ulid::Ulid {
        match self {
            Self::Task(id) | Self::Doc(id) => id,
        }
    }
}

/// Whoever asks, and from where. `me` is this computer, which says who the person is.
#[derive(Debug, Clone, Copy)]
pub struct Asking<'a> {
    pub paths: &'a Paths,
    pub state: &'a State,
    pub me: &'a DeviceId,
    pub zone: &'a TimeZone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// Not in this store, or its words have not arrived.
    Missing,
    /// The person hides it, it is the diary's, or it asks before it opens.
    KeptFromAgents,
}

/// The three parts, in the order they are sent. Each can be left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    pub memory: Option<String>,
    pub index: Option<String>,
    pub words: String,
    alone: Option<String>,
}

impl Context {
    /// The index for a message that goes without the memory, which then says what the memory would have.
    pub fn index_alone(&self) -> Option<&str> {
        self.alone.as_deref()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Leaving {
    pub start_here: Option<String>,
    pub compacted: Option<String>,
}

#[derive(Debug, Clone, Copy)]
enum Subject<'a> {
    Task(&'a Task),
    Doc(&'a Kept),
}

pub fn context(asking: &Asking, about: About) -> Result<Context, Refused> {
    let gate = Gate::new(asking, about);
    let subject = subject(&gate, about)?;
    let words = words::of(&gate, subject)?;
    let found = found::found(&gate, subject);
    let memory = memory::written(&gate, subject, &found);
    let told = memory.as_ref().map(|one| &one.steps);
    Ok(Context {
        index: index::written(&gate, subject, &found, told),
        alone: index::written(&gate, subject, &found, None),
        memory: memory.map(|one| one.text),
        words,
    })
}

/// The memory alone, for whoever reads the document or the task by another way.
pub fn memory(asking: &Asking, about: About) -> Result<Option<String>, Refused> {
    let gate = Gate::new(asking, about);
    let subject = subject(&gate, about)?;
    let found = found::found(&gate, subject);
    Ok(memory::written(&gate, subject, &found).map(|one| one.text))
}

/// What an agent leaves, ready to be written: without secrets, cut to its size, and nothing when it says what already
/// stands. An empty half lets go of the one before; one not given stays.
pub fn leaving(asking: &Asking, about: About, left: Leaving) -> Result<Option<Op>, Refused> {
    let gate = Gate::new(asking, about);
    let subject = subject(&gate, about)?;
    if let Subject::Doc(kept) = subject
        && !gate.notes_kept_on(kept)
    {
        return Err(Refused::KeptFromAgents);
    }
    let held = asking.state.agent_left.get(&subject.id());
    let half = |nth, said: Option<String>, had: Option<&crate::agent_left::Words>, most| {
        gate.marks_from(LEFT_MARKS + nth);
        let said = gate.to_keep(&said?, most);
        let same = had.map_or("", |one| one.text.as_str()) == said;
        (!same).then(|| (!said.is_empty()).then_some(said))
    };
    let d = AgentLeft {
        of: subject.thing(),
        start_here: half(
            0,
            left.start_here,
            held.and_then(|one| one.start_here.as_ref()),
            START_HERE_AT_MOST,
        ),
        compacted: half(
            10,
            left.compacted,
            held.and_then(|one| one.compacted.as_ref()),
            COMPACTED_AT_MOST,
        ),
    };
    let nothing = d.start_here.is_none() && d.compacted.is_none();
    Ok((!nothing).then_some(Op::AgentLeft { d }))
}

impl Subject<'_> {
    fn id(self) -> ulid::Ulid {
        match self {
            Self::Task(task) => task.id,
            Self::Doc(kept) => kept.id,
        }
    }

    fn thing(self) -> Thing {
        match self {
            Self::Task(task) => Thing::Task(task.id),
            Self::Doc(kept) => Thing::Doc(kept.id),
        }
    }
}

fn subject<'a>(gate: &Gate<'a>, about: About) -> Result<Subject<'a>, Refused> {
    let state = gate.state();
    let of_a_task = |id: TaskId| match state.tasks.contains_key(&id) {
        true => gate
            .task(id)
            .map(Subject::Task)
            .ok_or(Refused::KeptFromAgents),
        false => Err(Refused::Missing),
    };
    match about {
        About::Task(id) => of_a_task(id),
        About::Doc(id) => {
            let kept = state.docs.get(&id).ok_or(Refused::Missing)?;
            // The page of a task or of a step is that task's own words.
            match state.of_a_task(kept) {
                Some(task) => {
                    let whole = of_a_task(task)?;
                    let told = gate.doc(id).is_some();
                    told.then_some(whole).ok_or(Refused::KeptFromAgents)
                }
                None => gate
                    .doc(id)
                    .map(Subject::Doc)
                    .ok_or(Refused::KeptFromAgents),
            }
        }
    }
}

/// This computer's own, so what stands under a mark cannot be told by trying: apart from every other use of its secret.
fn key_of(paths: &Paths) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut hashed = Sha256::new();
    hashed.update(b"tisty.agent-context.v1\0");
    match crate::store::secret_kept(paths) {
        Some(secret) => hashed.update(secret),
        None => hashed.update(ulid::Ulid::generate().to_bytes()),
    }
    hashed.finalize().into()
}

fn made_at(id: ulid::Ulid) -> Option<Timestamp> {
    Timestamp::from_millisecond(i64::try_from(id.timestamp_ms()).ok()?).ok()
}

#[cfg(test)]
#[path = "agent_context_test.rs"]
mod tests;
