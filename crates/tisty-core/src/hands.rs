//! Whose words a document holds besides the person's own, and which words may be an agent's. Read from the log alone,
//! so every computer lands on the same answer.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::State;
use crate::event::{Event, Op, Telling, Way};

/// Someone other than the person's own typing who wrote in a document since they last approved it whole.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "hand", content = "of")]
pub enum Hand {
    Assistant,
    /// Approved in a Tisty that did not say where words came from, so a plugin's sheet may be among them.
    Earlier,
    Mirror(String),
    Plugin(String),
    Sheet(String),
    /// Nobody said: read back from the disk, or written by a Tisty that did not tell.
    Unknown,
}

fn plugin(event: &Event) -> Option<&str> {
    event.via.as_deref().and_then(crate::agent::plugin_in)
}

fn hand(event: &Event, assistant: bool) -> Option<Hand> {
    // A plugin may write from the agents' own device, and its name says more than the device does.
    if let Some(plugin) = plugin(event) {
        return Some(Hand::Plugin(plugin.to_owned()));
    }
    if assistant {
        return Some(Hand::Assistant);
    }
    match event.whence.as_ref().and_then(|said| said.way.as_ref()) {
        Some(Way::Typed | Way::Approved) => None,
        Some(Way::Sheet(plugin)) => Some(Hand::Sheet(plugin.clone())),
        Some(Way::Mirror(mirror)) => Some(Hand::Mirror(mirror.clone())),
        None => Some(Hand::Unknown),
    }
}

/// What a write leaves of the hands in a document. `agreed`: the person approved these very words with it.
pub(crate) fn after(
    hands: &mut BTreeSet<Hand>,
    event: &Event,
    assistant: bool,
    agreed: bool,
    changed: bool,
) {
    // Nobody approves through a plugin, whatever the plugin's write says.
    let agreed = agreed && plugin(event).is_none();
    let way = event.whence.as_ref().map(|said| said.way.as_ref());
    match way {
        Some(Some(Way::Approved)) if agreed => hands.clear(),
        // An earlier Tisty takes the words of a sheet as approved, and goes on approving what is typed over them.
        None if agreed => {
            hands.retain(|one| matches!(one, Hand::Sheet(_)));
            hands.insert(Hand::Earlier);
        }
        _ if changed => hands.extend(hand(event, assistant)),
        _ => {}
    }
}

fn talks(event: &Event) -> bool {
    event.whence.as_ref().is_some_and(|said| said.talks)
}

impl State {
    /// Marked for good: nothing a person does to the words around it says that these stopped being an agent's.
    pub(crate) fn talked_by(&mut self, event: &Event) {
        match &event.op {
            Op::TaskAdd { id, d } => self.turn_talked(*id, d.after),
            Op::StepAdd { id, d } => self.step_talked(*id, d.step),
            _ => {}
        }
        if !talks(event) {
            return;
        }
        let Some(id) = event.entity_id() else {
            return;
        };
        // Moving or putting a document away writes no word in it.
        if matches!(event.op, Op::DocAdd { .. } | Op::DocSaid { .. }) {
            // Another computer may write in what this one already threw away, and it can come back.
            let thrown = self.trash.get_mut(&id).map(|row| &mut row.kept);
            if let Some(kept) = self.docs.get_mut(&id).or(thrown) {
                kept.talked = true;
            }
        }
        if let Some(task) = self.tasks.get_mut(&id) {
            task.talked.insert(match &event.op {
                Op::StepAdd { d, .. } => d.step,
                Op::StepText { d, .. } => d.step,
                Op::StepDrop { d, .. } => d.step,
                Op::TaskLog { d, .. } => d.entry,
                Op::TaskLogEdit { d, .. } => d.entry,
                _ => id,
            });
        }
    }

    /// Whether something in this document was told by a plugin that conversed with an agent.
    pub fn talked_in(&self, file: &str) -> bool {
        self.docs
            .values()
            .chain(self.trash.values().map(|row| &row.kept))
            .any(|one| one.talked && one.file == file)
    }

    /// What to tell of words taken out of this document.
    pub fn telling_of(&self, file: &str) -> Telling {
        match self.talked_in(file) {
            true => Telling::All,
            false => Telling::None,
        }
    }

    /// Of what is about to be written, the words that were an agent's where Tisty takes them from: a task born in a
    /// document, and the page of a task or of a step, which opens with theirs.
    pub fn telling(&self, ops: &[Op]) -> Telling {
        let told = ops.iter().filter(|op| self.told_before(op));
        match told.filter_map(Op::words).collect::<BTreeSet<_>>() {
            none if none.is_empty() => Telling::None,
            these => Telling::These(these),
        }
    }

    fn told_before(&self, op: &Op) -> bool {
        match op {
            Op::TaskAdd { d, .. } => d.source.as_deref().is_some_and(|source| {
                let file = source.split_once('#').map_or(source, |(file, _)| file);
                self.talked_in(file)
            }),
            Op::DocAdd { d, .. } => match (d.task_of, d.step_of) {
                (Some(task), _) => self.each_turn(task).any(|turn| {
                    turn.talked.contains(&turn.id)
                        || turn.steps.iter().any(|one| turn.talked.contains(&one.id))
                }),
                (_, Some(step)) => self.tasks.values().any(|one| one.talked.contains(&step)),
                _ => false,
            },
            _ => false,
        }
    }

    // The next turn of a routine says the words of the one before, whoever closed it.
    fn turn_talked(&mut self, id: crate::TaskId, after: Option<crate::TaskId>) {
        let talked = after
            .and_then(|after| self.tasks.get(&after))
            .is_some_and(|before| before.talked.contains(&before.id));
        if talked && let Some(task) = self.tasks.get_mut(&id) {
            task.talked.insert(id);
        }
    }

    fn step_talked(&mut self, id: crate::TaskId, step: crate::model::StepId) {
        let talked = self.tasks.get(&id).is_some_and(|task| {
            let before = task
                .after
                .and_then(|after| self.tasks.get(&after))
                .filter(|before| !before.talked.is_empty());
            before.zip(task.step(step)).is_some_and(|(before, now)| {
                let mut same = before.steps.iter().filter(|one| one.text == now.text);
                same.any(|one| before.talked.contains(&one.id))
            })
        });
        if talked && let Some(task) = self.tasks.get_mut(&id) {
            task.talked.insert(step);
        }
    }
}

#[cfg(test)]
#[path = "hands_test.rs"]
mod tests;
