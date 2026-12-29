use std::collections::{BTreeSet, HashMap, HashSet};

use tisty_markdown::refs::{Kind, Ref};

use super::gate::{Gate, task_at};
use super::labels;
use super::names::Meant;
use super::{About, Subject};
use crate::links::Brain;
use crate::model::{DocId, Kept, Task, TaskId};
use crate::references::{Aim, Gathered, Origin, gathered, linked_in};
use crate::task_state::last_moved;

/// Past this, what moved longest ago is only counted.
const TASKS_AT_MOST: usize = 60;
/// Far past what an index has room for: past it a text is only links.
const LINKS_AT_MOST: usize = 2_000;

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
        let itself = Some(task.id) == own;
        let read = (itself && gate.pages_told(task)).then_some(docs.as_path());
        let (named, put): (Vec<_>, Vec<_>) = gathered(gate.state(), read, task)
            .into_iter()
            .partition(|one| one.from == Origin::Link);
        references.extend(put.iter().map(|one| (Some(*task), one.clone())));
        if itself {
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
fn written_in<'a>(gate: &Gate<'a>, kept: &'a Kept) -> Vec<Gathered> {
    let state = gate.state();
    let docs = gate.asking.paths.docs();
    let Ok(body) = crate::docs::read(&docs, &kept.file) else {
        return Vec::new();
    };
    let leads = labels::leads(&body, LINKS_AT_MOST);
    let mut links = leads.links;
    if !gate.theirs(kept) {
        let address = |target: String| Ref {
            kind: Kind::Link,
            target,
            label: None,
        };
        let ids = body.split(|one: char| !one.is_ascii_alphanumeric());
        let ids = ids.filter_map(|one| gate.task(one.parse().ok()?));
        links.extend(ids.take(LINKS_AT_MOST).map(|one| address(task_at(one))));
        let titled = leads.titles.iter().filter_map(|named| titled(gate, named));
        links.extend(titled.map(address));
    }
    let mut all = linked_in(state, links);
    all.retain(|one| !leads_to(gate, one, kept.id));
    all
}

// Two things of one title are told apart by nothing, so neither is meant.
fn titled(gate: &Gate, named: &[String]) -> Option<String> {
    let told = named.iter().find_map(|one| match gate.meant(one) {
        Meant::Told(all) => Some(all),
        _ => None,
    })?;
    let mut docs = told.into_iter().filter_map(|one| match one {
        About::Doc(id) => gate.doc(id),
        About::Task(_) => None,
    });
    let one = docs.next()?;
    docs.next().is_none().then(|| gate.doc_at(one))
}

fn leads_to(gate: &Gate, one: &Gathered, doc: DocId) -> bool {
    one.target.as_deref().is_some_and(
        |at| matches!(Aim::at(gate.state(), at), Aim::Doc { id, .. } if id == doc.to_string()),
    )
}

fn linked_to<'a>(gate: &Gate<'a>, kept: &'a Kept, own_links: &[Gathered]) -> BTreeSet<TaskId> {
    let state = gate.state();
    // Another person's words choose nothing of the person's: what they lead to stays a line of the index.
    let mine = !gate.theirs(kept);
    let named = own_links.iter().filter(|_| mine).filter_map(|one| {
        match Aim::at(state, one.target.as_deref()?) {
            Aim::Task(id) => Some(id),
            _ => None,
        }
    });
    let mut all: BTreeSet<TaskId> = named.chain(kept.with_task.filter(|_| mine)).collect();
    let id = kept.id.to_string();
    let names = |text: &str| {
        (text.contains(&kept.file) || text.contains(&id))
            && linked_in(state, crate::refs::extract(text))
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
