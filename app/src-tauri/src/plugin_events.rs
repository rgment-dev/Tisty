use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};

use tisty_core::event::{Layer, Written};
use tisty_core::model::{DocId, FolderId, Kept, ListId};
use tisty_core::{State, TaskId};
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::bridge::Method;
use tisty_plugin::bridge::{PRIVATE, Target, holds, reaches};
use tisty_plugin::calls::Partly;
use tisty_plugin::calls::changes::{Became, MOST_CHANGES, TaskChange};
use tisty_plugin::record::Installed;

use crate::Session;
use crate::plugin_bridge::Fault;
use crate::plugins::door::folders::folder_reached;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::door::pass::let_in;
use crate::plugins::door::reach::doc_reached;
use crate::plugins::door::reach::page_reached;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::found::caught_up;
use crate::to_window::{Saved, ToWindow};

#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::calls::docs::cards::folders;

const READS: &str = "tasks.read";
const READS_DOCS: &str = "docs.read";

const LAYERS: [Layer; 2] = [Layer::Tasks, Layer::Docs];

const fn bit(layer: Layer) -> u8 {
    match layer {
        Layer::Tasks => 1,
        Layer::Docs => 2,
    }
}

// Zero until a plugin hears a kind the core writes, so the watch does nothing more for plugins until then.
#[derive(Default)]
pub struct Hearing(AtomicU8);

impl Hearing {
    pub fn set(&self, kinds: &[String]) {
        let wanted = LAYERS
            .iter()
            .filter(|layer| kinds.iter().any(|kind| kind == layer.name()))
            .fold(0, |all, layer| all | bit(*layer));
        self.0.store(wanted, Ordering::Release);
    }

    pub fn any(&self) -> bool {
        self.0.load(Ordering::Acquire) != 0
    }

    pub fn heard(&self, written: &BTreeSet<Layer>) -> Vec<&'static str> {
        let wanted = self.0.load(Ordering::Acquire);
        written
            .iter()
            .filter(|layer| wanted & bit(**layer) != 0)
            .map(|layer| layer.name())
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stood {
    open: bool,
    folded: bool,
    list: Option<ListId>,
}

pub type Stands = HashMap<TaskId, Stood>;

pub fn stands(state: &State) -> Stands {
    state
        .tasks
        .values()
        .map(|task| {
            let stood = Stood {
                open: task.is_open(),
                folded: task.folded(),
                list: task.list,
            };
            (task.id, stood)
        })
        .collect()
}

fn became(was: Option<&Stood>, is: Option<&Stood>) -> Option<Became> {
    match (was, is) {
        (None, None) => None,
        (None, Some(_)) => Some(Became::Created),
        (Some(_), None) => Some(Became::Removed),
        (Some(was), Some(is)) => Some(match (was.open, is.open) {
            (true, false) => Became::Closed,
            (false, true) => Became::Reopened,
            _ => Became::Changed,
        }),
    }
}

fn reached(record: &Installed, stood: &Stood) -> bool {
    let list = stood.list.map(|one| one.to_string());
    let list = list.as_deref();
    !stood.folded && reaches(record, READS, Target::Task { list })
}

// A copy goes inside its twin, or comes out of it, by what was written on the other alone, or on a page of either.
fn with_twins(written: &Written, before: &Stands, now: &Stands) -> Written {
    let mut written = written.clone();
    let folded = |all: &Stands, id: &TaskId| all.get(id).map(|one| one.folded);
    let moved: Vec<TaskId> = now
        .keys()
        .filter(|id| folded(before, id).is_some_and(|was| Some(was) != folded(now, id)))
        .copied()
        .collect();
    if !moved.is_empty() {
        written.layers.insert(Layer::Tasks);
        written.tasks.extend(moved);
    }
    written
}

pub fn told(
    record: &Installed,
    written: &Written,
    before: &Stands,
    now: &Stands,
) -> Option<Partly<TaskChange>> {
    let unsaid = Partly {
        items: Vec::new(),
        more: true,
    };
    if !holds(record, READS) || written.unnamed {
        return Some(unsaid);
    }
    let within =
        |all: &Stands, id: &TaskId| all.get(id).filter(|one| reached(record, one)).copied();
    let items: Vec<TaskChange> = written
        .tasks
        .iter()
        .filter_map(|id| {
            let change = became(within(before, id).as_ref(), within(now, id).as_ref())?;
            Some(TaskChange {
                id: id.to_string(),
                change,
            })
        })
        .take(MOST_CHANGES + 1)
        .collect();
    match items.len() {
        0 => None,
        many if many > MOST_CHANGES => Some(unsaid),
        _ => Some(Partly { items, more: false }),
    }
}

fn paper_reached(state: &State, record: &Installed, kept: &Kept) -> bool {
    match state.of_a_task(kept) {
        Some(task) => page_reached(state, record, kept, task),
        None => doc_reached(state, record, kept),
    }
}

// One out of its reach before and after stays unsaid: that alone would tell when the person writes.
fn papers_told(record: &Installed, written: &Written, was: &State, now: &State) -> bool {
    let reads = || [READS_DOCS, PRIVATE].iter().any(|one| holds(record, one));
    let within = |state: &State| {
        let mut docs = written.docs.iter().filter_map(|id| state.docs.get(id));
        docs.any(|kept| paper_reached(state, record, kept))
            || written
                .folders
                .iter()
                .any(|id| state.folders.contains_key(id) && folder_reached(state, record, *id))
    };
    (written.unread && reads())
        || within(now)
        || within(was)
        || put_away_with(record, &written.folders, was, now)
}

/// A page is one or two under its document, and a loop two computers made ends here.
const MOST_ABOVE: usize = 8;

/// Which of them changed, for a plugin that takes their names. One that changed out of its reach is not even counted.
fn docs_told(
    record: &Installed,
    written: &Written,
    was: &State,
    now: &State,
) -> Option<Partly<TaskChange>> {
    let told = papers_told(record, written, was, now);
    if !told && !record.speaks_next() {
        return None;
    }
    let unsaid = Partly {
        items: Vec::new(),
        more: true,
    };
    let moved = put_away_with(record, &written.folders, was, now);
    if told && (!record.speaks_next() || written.unread || moved) {
        return Some(unsaid);
    }
    let within = |state: &State, id: &DocId| {
        let kept = state.docs.get(id)?;
        paper_reached(state, record, kept).then(|| kept.file.clone())
    };
    let one = |id: &DocId| {
        let (before, after) = (within(was, id), within(now, id));
        let change = match (&before, &after) {
            (None, None) => return None,
            (None, Some(_)) => Became::Created,
            (Some(_), None) => Became::Removed,
            (Some(_), Some(_)) => Became::Changed,
        };
        let id = after.or(before)?;
        Some(TaskChange { id, change })
    };
    let mut items: Vec<TaskChange> = written.docs.iter().filter_map(one).collect();
    // What shuts, puts away or moves a document does it to its pages too, and only the document is written.
    let under = |state: &State| {
        let its = state.docs.values().filter(|kept| {
            let up = |kept: &&Kept| kept.page_of.and_then(|up| state.docs.get(&up));
            let mut above = std::iter::successors(up(kept), up).take(MOST_ABOVE);
            above.any(|up| written.docs.contains(&up.id))
        });
        its.map(|kept| kept.id).collect::<BTreeSet<DocId>>()
    };
    let mut pages = under(was);
    pages.append(&mut under(now));
    let pages = pages.iter().filter(|id| !written.docs.contains(*id));
    let stands = |state: &State, id: &DocId| {
        let kept = state.docs.get(id)?;
        Some((kept.folder, state.shut(*id), state.held_away(kept)))
    };
    let pages = pages.filter(|id| stands(was, id) != stands(now, id));
    items.extend(pages.filter_map(one));
    // What it reaches of a folder changed too, and folders are not named.
    let folders = written.folders.iter().any(|id| {
        let told =
            |state: &State| state.folders.contains_key(id) && folder_reached(state, record, *id);
        told(was) || told(now)
    });
    if !told && items.is_empty() {
        return None;
    }
    Some(
        match folders || items.is_empty() || items.len() > MOST_CHANGES {
            true => unsaid,
            false => Partly { items, more: false },
        },
    )
}

// A folder is archived, and brought back, with all that stands below it, which says nothing of its own.
fn put_away_with(
    record: &Installed,
    written: &BTreeSet<FolderId>,
    was: &State,
    now: &State,
) -> bool {
    if written.is_empty() {
        return false;
    }
    let below = |state: &State, at: Option<FolderId>| {
        let up = |one: &FolderId| state.folders.get(one)?.parent;
        std::iter::successors(at, up)
            .take(tisty_core::model::DEEPEST + 1)
            .any(|one| written.contains(&one))
    };
    let folder = |state: &State, id: &FolderId| {
        (state.folders.contains_key(id) && folder_reached(state, record, *id))
            .then(|| state.folder_away(*id))
    };
    let paper = |state: &State, id: &DocId| {
        let kept = state.docs.get(id)?;
        paper_reached(state, record, kept).then(|| state.held_away(kept))
    };
    let moved = |state: &State| {
        let mut folders = state.folders.keys().filter(|id| below(state, Some(**id)));
        let mut docs = state
            .docs
            .iter()
            .filter(|(_, kept)| below(state, kept.folder))
            .map(|(id, _)| id);
        folders.any(|id| folder(was, id) != folder(now, id))
            || docs.any(|id| paper(was, id) != paper(now, id))
    };
    moved(was) || moved(now)
}

// What a task says of itself reaches its pages, and what is put away with it: they are reached and stand as it does.
#[cfg(tisty_flag = "plugin_api_next")]
fn pages_touched(record: &Installed, written: &Written, was: &State, now: &State) -> bool {
    let reads = [READS_DOCS, PRIVATE].iter().any(|one| holds(record, one));
    if !reads || (written.tasks.is_empty() && !written.unnamed) {
        return false;
    }
    let stands = |state: &State, id: &DocId| {
        let kept = state.docs.get(id)?;
        paper_reached(state, record, kept).then(|| state.held_away(kept))
    };
    now.docs.iter().any(|(id, kept)| {
        let after = stands(now, id);
        let of_one = || {
            now.of_a_task(kept)
                .is_some_and(|task| written.tasks.contains(&task))
        };
        stands(was, id) != after || (after.is_some() && of_one())
    })
}

// A folder may be named to who reads only what stands in it, and that alone does not reach the folder.
#[cfg(tisty_flag = "plugin_api_next")]
fn folders_touched(record: &Installed, written: &Written, was: &State, now: &State) -> bool {
    let Ok(pass) = let_in(record.clone(), Method::DocsListFolders) else {
        return false;
    };
    let told = |state: &State| serde_json::to_value(folders(state, &pass)).ok();
    !written.folders.is_empty() && holds(record, PRIVATE) && told(was) != told(now)
}

// Of a list written on, only who reaches it hears.
#[cfg(tisty_flag = "plugin_api_next")]
fn lists_touched(record: &Installed, written: &Written, was: &State, now: &State) -> bool {
    let seen = |state: &State| -> Vec<_> {
        let within = |id: &ListId| {
            let list = id.to_string();
            reaches(record, READS, Target::Task { list: Some(&list) })
        };
        let all = state.lists.iter().filter(|(id, _)| within(id));
        all.map(|(_, list)| list.clone()).collect()
    };
    written.unnamed && (written.unread || seen(was) != seen(now))
}

#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn types_judged((was, now): (&State, &State)) -> bool {
    let of = |state: &State| (state.policies.told_by_doc_policy, state.diary_open);
    was.policies.kinds != now.policies.kinds || of(was) != of(now)
}

/// The layers of a save that a plugin can tell from how all was, by its reach before or after it. None says that
/// nothing it reaches moved, and that alone would tell when the person writes.
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn touched(
    record: &Installed,
    written: &Written,
    (before, now): (&Stands, &Stands),
    (was, state): (&State, &State),
) -> Vec<Layer> {
    let written = &with_twins(written, before, now);
    // A copy folded inside its twin is in no list, and still answers to its own id.
    let within = |all: &Stands, id: &TaskId| {
        let stood = all.get(id).map(|one| Stood {
            folded: false,
            ..*one
        });
        stood.is_some_and(|one| reached(record, &one))
    };
    let mut its = written.tasks.iter();
    let tasks = holds(record, READS)
        && (lists_touched(record, written, was, state)
            || its.any(|id| within(before, id) || within(now, id)));
    let docs = docs_told(record, written, was, state).is_some()
        || pages_touched(record, written, was, state)
        || folders_touched(record, written, was, state);
    let all = [(tasks, Layer::Tasks), (docs, Layer::Docs)];
    all.into_iter()
        .filter_map(|(moved, layer)| moved.then_some(layer))
        .collect()
}

pub fn wanted(app: &tauri::AppHandle) -> bool {
    use tauri::Manager;
    app.try_state::<Hearing>()
        .is_some_and(|hearing| hearing.any())
}

/// What is said of a save, if any plugin hears it, once the session they read from holds it too.
pub(crate) fn news(
    session: &Mutex<Session>,
    (hearing, approved): (&Hearing, &Approved),
    written: &Written,
    before: &Stands,
    (was, state): (&State, &State),
) -> Result<Option<Saved>, Fault> {
    let now = stands(state);
    let written = &with_twins(written, before, &now);
    let kinds = hearing.heard(&written.layers);
    if kinds.is_empty() {
        return Ok(None);
    }
    caught_up(session)?;
    let mut saved = Saved {
        kinds,
        ..Saved::default()
    };
    if saved.kinds.contains(&Layer::Tasks.name()) {
        saved.tasks = hearing_of(approved, Layer::Tasks.name())
            .iter()
            .filter_map(|record| Some((record.id.clone(), told(record, written, before, &now)?)))
            .collect();
    }
    if saved.kinds.contains(&Layer::Docs.name()) {
        saved.docs = hearing_of(approved, Layer::Docs.name())
            .into_iter()
            .filter_map(|record| {
                let told = docs_told(&record, written, was, state)?;
                Some((record.id, told))
            })
            .collect();
    }
    Ok(Some(saved))
}

fn hearing_of(approved: &Approved, kind: &str) -> Vec<Installed> {
    let hears = |record: &Installed| {
        crate::plugins::running::open::heard(record)
            .iter()
            .any(|one| one == kind)
    };
    approved.records().into_iter().filter(hears).collect()
}

/// Whether it was told, or had nothing to tell: what could not be read yet is told with the next save or round.
pub fn tell(
    app: &tauri::AppHandle,
    written: &Written,
    before: &Stands,
    states: (&State, &State),
) -> bool {
    use tauri::Manager;
    let (Some(session), Some(hearing), Some(approved)) = (
        app.try_state::<Mutex<Session>>(),
        app.try_state::<Hearing>(),
        app.try_state::<Approved>(),
    ) else {
        return true;
    };
    match news(&session, (&hearing, &approved), written, before, states) {
        Ok(Some(saved)) => {
            let _ = ToWindow::Saved(saved).everywhere(app);
            true
        }
        said => said.is_ok(),
    }
}

#[tauri::command]
pub fn plugins_hear(kinds: Vec<String>, hearing: tauri::State<'_, Hearing>) {
    hearing.set(&kinds);
}

#[cfg(test)]
#[path = "plugin_events_test.rs"]
mod tests;
