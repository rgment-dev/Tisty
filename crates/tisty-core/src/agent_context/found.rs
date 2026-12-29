use std::collections::{BTreeSet, HashMap, HashSet};

use tisty_markdown::named::{Named, spots};

use super::Subject;
use super::gate::Gate;
use crate::links::Brain;
use crate::model::{DocId, Kept, Task, TaskId};
use crate::references::{Aim, Gathered, Origin, gathered, linked_in};
use crate::task_state::last_moved;

/// Past this, what moved longest ago is only counted.
const TASKS_AT_MOST: usize = 60;

pub(super) struct Found<'a> {
    /// What the memory is read from: the task itself, or the tasks a document belongs with, and the parts of each.
    pub(super) tasks: Vec<&'a Task>,
    pub(super) mothers: Vec<&'a Task>,
    pub(super) references: Vec<(Option<&'a Task>, Gathered)>,
    pub(super) tasks_left: usize,
    kept: HashMap<TaskId, Vec<Gathered>>,
}

impl Found<'_> {
    /// The records and the references put on a task, without what its words only name.
    pub(super) fn kept_on(&self, task: &Task) -> &[Gathered] {
        self.kept.get(&task.id).map_or(&[], Vec::as_slice)
    }
}

pub(super) fn found<'a>(gate: &Gate<'a>, subject: Subject<'a>) -> Found<'a> {
    let own_links = match subject {
        Subject::Doc(kept) => written_in(gate, kept),
        Subject::Task(_) => Vec::new(),
    };
    let mut tasks: Vec<&Task> = Vec::new();
    let mut seen: HashSet<TaskId> = HashSet::new();
    let mut take = |task: &'a Task, tasks: &mut Vec<&'a Task>| {
        if seen.insert(task.id) {
            tasks.push(task);
        }
    };
    match subject {
        Subject::Task(task) => take(task, &mut tasks),
        Subject::Doc(kept) => {
            for id in linked_to(gate, kept, &own_links) {
                if let Some(task) = gate.task(id) {
                    take(task, &mut tasks);
                }
            }
        }
    }
    let direct: HashSet<TaskId> = tasks.iter().map(|one| one.id).collect();
    for whole in tasks.clone() {
        for part in crate::mother::parts_of(gate.state(), whole.id) {
            if let Some(part) = gate.task(part.id) {
                take(part, &mut tasks);
            }
        }
    }
    let own = match subject {
        Subject::Task(task) => Some(task.id),
        Subject::Doc(_) => None,
    };
    tasks.sort_by_key(|one| {
        (
            !direct.contains(&one.id),
            std::cmp::Reverse(last_moved(one)),
            one.id,
        )
    });
    let past = tasks.split_off(tasks.len().min(TASKS_AT_MOST));
    let mut mothers: Vec<&Task> = Vec::new();
    for whole in tasks.iter().filter_map(|one| gate.task(one.part_of?)) {
        let known = tasks.iter().chain(&mothers).any(|one| one.id == whole.id);
        if !known {
            mothers.push(whole);
        }
    }
    let told = |one: &&&Task| !mothers.iter().any(|whole| whole.id == one.id);
    let tasks_left = past.iter().filter(told).count();
    let docs = gate.asking.paths.docs();
    let mut kept = HashMap::new();
    let mut references: Vec<(Option<&Task>, Gathered)> =
        own_links.into_iter().map(|one| (None, one)).collect();
    for task in &tasks {
        // What the words of a linked task name in passing is that task's to tell.
        let read = (Some(task.id) == own).then_some(docs.as_path());
        let (named, put): (Vec<_>, Vec<_>) = gathered(gate.state(), read, task)
            .into_iter()
            .partition(|one| one.from == Origin::Link);
        references.extend(put.iter().map(|one| (Some(*task), one.clone())));
        if read.is_some() {
            references.extend(named.into_iter().map(|one| (Some(*task), one)));
        }
        kept.insert(task.id, put);
    }
    once_each(gate, subject, &tasks, &mut references);
    Found {
        tasks,
        mothers,
        references,
        tasks_left,
        kept,
    }
}

/// What a document's own words lead to. What another person wrote is followed by its address alone: by a title they could
/// name whatever they liked.
fn written_in(gate: &Gate, kept: &Kept) -> Vec<Gathered> {
    let state = gate.state();
    let docs = gate.asking.paths.docs();
    let Ok(body) = crate::docs::read(&docs, &kept.file) else {
        return Vec::new();
    };
    let mut all = linked_in(state, &body);
    if gate.author(kept).is_none() {
        for spot in spots(&body) {
            let target = match spot.named {
                Named::Id(id) => id
                    .parse::<TaskId>()
                    .ok()
                    .and_then(|id| gate.task(id))
                    .map(super::gate::task_at),
                Named::Wiki(title) => titled(gate, &title),
                Named::Quoted(_) => None,
            };
            let link = target.map(|target| linked_in(state, &format!("[]({target})")));
            all.extend(link.into_iter().flatten());
        }
    }
    let mut seen = HashSet::new();
    all.retain(|one| seen.insert(one.id) && !leads_to(gate, one, kept.id));
    all
}

// Two things of one title are told apart by nothing, so neither is meant.
fn titled(gate: &Gate, title: &str) -> Option<String> {
    let state = gate.state();
    let sought = crate::text::folded(title.trim());
    let mut named = state.docs.values().filter(|one| {
        one.title
            .as_deref()
            .is_some_and(|said| crate::text::folded(said.trim()) == sought)
    });
    let one = named.next()?;
    let alone = named.next().is_none() && gate.author(one).is_none();
    alone
        .then(|| gate.doc(one.id))
        .flatten()
        .map(|one| gate.doc_at(one))
}

fn leads_to(gate: &Gate, one: &Gathered, doc: DocId) -> bool {
    one.target.as_deref().is_some_and(
        |at| matches!(Aim::at(gate.state(), at), Aim::Doc { id, .. } if id == doc.to_string()),
    )
}

fn linked_to(gate: &Gate, kept: &Kept, own_links: &[Gathered]) -> BTreeSet<TaskId> {
    let state = gate.state();
    // Another person's words choose nothing of the person's: what they lead to stays a line of the index.
    let mine = gate.author(kept).is_none();
    let named = own_links.iter().filter(|_| mine).filter_map(|one| {
        match Aim::at(state, one.target.as_deref()?) {
            Aim::Task(id) => Some(id),
            _ => None,
        }
    });
    let mut all: BTreeSet<TaskId> = named.chain(kept.with_task).collect();
    let id = kept.id.to_string();
    let names = |text: &str| {
        (text.contains(&kept.file) || text.contains(&id))
            && linked_in(state, text)
                .iter()
                .any(|one| leads_to(gate, one, kept.id))
    };
    let telling = state.tasks.values().filter(|task| {
        let referred = task.referred.iter().filter_map(|one| one.target.as_deref());
        let said = task
            .description
            .as_deref()
            .into_iter()
            .chain(task.journal().map(|one| one.body.as_str()))
            .chain(task.steps.iter().map(|one| one.text.as_str()));
        referred
            .map(|at| Aim::at(state, at))
            .any(|aim| matches!(aim, Aim::Doc { id: other, .. } if other == id))
            || said.into_iter().any(names)
    });
    all.extend(telling.map(|one| one.id));
    // Their pages are on the disk, and the index of links has read them already. It gives ids alone: what each one is
    // called, and whether it may be told, is read from the state.
    let paged = Brain::looked_at(gate.asking.paths.cache())
        .and_then(|brain| brain.pointing_at(&kept.file).ok().flatten())
        .unwrap_or_default();
    all.extend(
        paged
            .iter()
            .filter(|one| one.kind == "task")
            .filter_map(|one| one.id.parse::<TaskId>().ok()),
    );
    all
}

fn once_each(
    gate: &Gate,
    subject: Subject,
    tasks: &[&Task],
    references: &mut Vec<(Option<&Task>, Gathered)>,
) {
    let listed: HashSet<TaskId> = tasks.iter().map(|one| one.id).collect();
    let mut seen = HashSet::new();
    references.retain(|(_, one)| {
        let aim = one.target.as_deref().map(|at| Aim::at(gate.state(), at));
        let listed = matches!(aim, Some(Aim::Task(id)) if listed.contains(&id));
        let the_subject = matches!(subject, Subject::Doc(kept) if leads_to(gate, one, kept.id));
        !listed && !the_subject && seen.insert(one.id)
    });
}
