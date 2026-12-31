use std::collections::{BTreeMap, BTreeSet};

use tisty_core::event::Event;
use tisty_core::model::TaskId;
use tisty_core::{Op, State};
use ulid::Ulid;

use super::touching::{backs_a_reference, touched_task, what_it_touched};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Moving {
    Task(TaskId),
    Paper(Ulid),
}

impl Moving {
    pub(super) fn is_task(self) -> bool {
        matches!(self, Moving::Task(_))
    }

    pub(super) fn key(self) -> String {
        match self {
            Moving::Task(id) => format!("task {id}"),
            Moving::Paper(id) => format!("doc {id}"),
        }
    }
}

pub(super) fn moving(
    state: &State,
    owners: &BTreeMap<String, TaskId>,
    event: &Event,
) -> Option<Moving> {
    // An agent's note leaves the document as it was.
    if matches!(event.op, Op::DocGist { .. }) {
        return None;
    }
    let (named, id) = what_it_touched(event)?;
    if backs_a_reference(state, event) {
        return None;
    }
    if let Some(task) = touched_task(state, owners, &named, &id) {
        return state
            .tasks
            .get(&task)
            .filter(|one| !one.folded())
            .map(|_| Moving::Task(task));
    }
    if !named.starts_with("doc.") {
        return None;
    }
    let id = id.parse::<Ulid>().ok()?;
    let kept = state.docs.get(&id)?;
    state.of_a_task(kept).is_none().then_some(Moving::Paper(id))
}

/// What one item went through since, in the order it happened.
pub(super) struct Went {
    pub(super) item: Moving,
    pub(super) others: BTreeSet<String>,
    pub(super) hands: BTreeSet<String>,
    did: Vec<(Did, usize)>,
    pub(super) last: jiff::Timestamp,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Did {
    one: &'static str,
    many: &'static str,
}

const fn did(one: &'static str, many: &'static str) -> Did {
    Did { one, many }
}

// A word that reads the same for one and for many is said once, uncounted; the rest are counted.
// A step taken off in the same write that adds steps to another task was handed on, not dropped:
// `dropped` stays for a step set aside.
fn what_it_did(event: &Event, handed: bool) -> Did {
    if let Op::TaskResolve { d, .. } = &event.op {
        return match d.drop {
            true => did("said not doing", "said not doing"),
            false => did("said done", "said done"),
        };
    }
    let named = what_it_touched(event).map(|(named, _)| named);
    match named.as_deref() {
        Some("task.add" | "doc.add") => did("created", "created"),
        Some("task.step.add") => did("step planned", "steps planned"),
        Some("task.step.done") => did("step ticked", "steps ticked"),
        Some("task.step.said") => did("step said done", "steps said done"),
        Some("task.step.undone" | "task.step.unsaid") => did("step unticked", "steps unticked"),
        Some("task.step.drop") => did("step dropped", "steps dropped"),
        Some("task.step.remove") if handed => did("step handed on", "steps handed on"),
        Some("task.step.remove") => did("step taken off", "steps taken off"),
        Some("task.log") => did("note", "notes"),
        Some("task.log.edit") => did("note reworded", "notes reworded"),
        Some("task.record" | "task.record.stage") => did("record", "records"),
        Some("task.ref") => did("reference", "references"),
        Some("task.paged" | "doc.said") => did("written", "written"),
        Some("task.done") => did("closed", "closed"),
        Some("task.reopen") => did("reopened", "reopened"),
        Some("task.drop") => did("dropped", "dropped"),
        Some("task.move" | "doc.move") => did("moved", "moved"),
        Some("doc.archive" | "task.hide") => did("put away", "put away"),
        Some("doc.flag") => did("flagged", "flagged"),
        _ => did("edited", "edited"),
    }
}

impl Went {
    pub(super) fn new(item: Moving, at: jiff::Timestamp) -> Self {
        Went {
            item,
            others: BTreeSet::new(),
            hands: BTreeSet::new(),
            did: Vec::new(),
            last: at,
        }
    }

    pub(super) fn heard(
        &mut self,
        event: &Event,
        handed: bool,
        other: Option<String>,
        hand: String,
    ) {
        self.others.extend(other);
        self.hands.insert(hand);
        self.last = self.last.max(event.timestamp);
        let done = what_it_did(event, handed);
        match self.did.iter_mut().find(|(was, _)| *was == done) {
            Some((_, times)) => *times += 1,
            None => self.did.push((done, 1)),
        }
    }

    pub(super) fn said(&self) -> String {
        self.did
            .iter()
            .map(|(done, times)| match (done.one == done.many, *times) {
                (true, _) => done.one.to_string(),
                (false, 1) => format!("1 {}", done.one),
                (false, _) => format!("{times} {}", done.many),
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// For each write, the tasks it added steps to.
pub(super) fn steps_landed(log: &[Event]) -> BTreeMap<ulid::Ulid, BTreeSet<String>> {
    let mut landed: BTreeMap<ulid::Ulid, BTreeSet<String>> = BTreeMap::new();
    for one in log {
        if let Some(tx) = one.batch
            && let Some((named, id)) = what_it_touched(one)
            && named == "task.step.add"
        {
            landed.entry(tx).or_default().insert(id);
        }
    }
    landed
}

// Taken off a task in the write that added steps to another, the steps went on there.
pub(super) fn handed_on(landed: &BTreeMap<ulid::Ulid, BTreeSet<String>>, event: &Event) -> bool {
    let Some(tx) = event.batch else {
        return false;
    };
    match what_it_touched(event) {
        Some((named, id)) if named == "task.step.remove" => landed
            .get(&tx)
            .is_some_and(|tasks| tasks.iter().any(|one| *one != id)),
        _ => false,
    }
}
