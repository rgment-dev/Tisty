use std::path::Path;

use tisty_core::api::documents::policy::{self, Plugins};
use tisty_core::model::FolderId;
use tisty_core::model::Kept;
use tisty_core::{State, Task};
use tisty_plugin::bridge::{
    Kind, LINKED, Method, Seen, Target, holds, reaches, reaches_root, unlocks,
};
use tisty_plugin::manifest::Root;
use tisty_plugin::record::Installed;

use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::found::{folders_up, list_of};

impl Approved {
    /// Whether that plugin is open now and holds that permission.
    pub(crate) fn allows(&self, id: &str, permission: &str) -> bool {
        self.is_open_as(id, |now| holds(now, permission))
    }

    // Whether a call let in with `record` still may go on: its plugin open, and what `method` needs granted as it was.
    pub fn stands(&self, record: &Installed, method: Method) -> bool {
        let of = |one: &Installed| {
            let its = one.granted.iter().filter(|it| match method {
                Method::LinkedAsk | Method::LinkedCheck => LINKED.contains(&it.id.as_str()),
                _ => {
                    it.id == method.permission()
                        || method.beside().contains(&it.id.as_str())
                        || method.also() == Some(it.id.as_str())
                        || (method == Method::DocsMoveEntry
                            && it.id == crate::plugins::asking::tasks::PERMISSION)
                }
            });
            its.cloned().collect::<Vec<_>>()
        };
        // A call of the next minor may lean on more than what opened it, as what it names or watches: any taken back ends it.
        let given = |now: &Installed| match method {
            Method::Next(_) => record.granted.iter().all(|one| now.granted.contains(one)),
            _ => of(now) == of(record),
        };
        // What more it reads of came only with these: one given meanwhile ends nothing, and one taken back does.
        let read = |now: &Installed| {
            let mut all = record.granted.iter();
            all.all(|one| !tells_of(method).contains(&one.id.as_str()) || now.granted.contains(one))
        };
        // A file approved meanwhile ends nothing; one taken back does.
        let files = |now: &Installed| {
            !method.permission().starts_with("linked.")
                || record.linked.iter().all(|one| now.linked.contains(one))
        };
        self.is_open_as(&record.id, |now| {
            now.print == record.print && given(now) && read(now) && files(now)
        })
    }
}

/// The permissions that put something in its answer without being asked for to make the call.
fn tells_of(method: Method) -> &'static [&'static str] {
    use tisty_plugin::bridge::{LOCKED, PRIVATE};
    match method {
        Method::TasksGet | Method::TasksSearch => &["docs.read", PRIVATE, LOCKED],
        Method::LinksGetNetwork
        | Method::LinksGetCard
        | Method::LinksGetFile
        | Method::LinksGetPreview => &["tasks.read", "docs.read", PRIVATE, LOCKED],
        _ if matches!(
            method.permission(),
            "docs.read" | "agents.read" | "agents.resolve"
        ) =>
        {
            &[LOCKED]
        }
        _ => &[],
    }
}

// What it could not read by itself is not there for it, and a folder the person narrowed its reading to holds here too.
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn doc_reached_by(
    state: &State,
    record: &Installed,
    kept: &Kept,
    permission: &str,
) -> bool {
    doc_within(state, record, kept, permission)
        && (!tisty_plugin::bridge::holds(record, "docs.read") || doc_reached(state, record, kept))
}

pub(crate) fn task_reached(record: &Installed, task: &Task) -> bool {
    !task.folded() && task_within(record, task)
}

/// Named by its id: a copy shown inside its twin is in no list, and still answers to its own.
pub(crate) fn task_within(record: &Installed, task: &Task) -> bool {
    !task.put_away() && in_reach(record, list_of(task).as_deref())
}

/// Whether it reads the tasks of that list, or those in none.
fn in_reach(record: &Installed, list: Option<&str>) -> bool {
    reaches(record, "tasks.read", Target::Task { list })
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Ruled {
    pub(crate) seen: Seen,
    types: Vec<String>,
}

impl Ruled {
    pub(crate) fn kind(&self) -> Kind<'_> {
        Kind {
            seen: self.seen,
            types: &self.types,
        }
    }
}

pub(crate) fn ruled_for(state: &State, plugin: &str, kept: &Kept) -> Ruled {
    let class = policy::class_unread(state, kept);
    let types = || policy::marked::types_of(state, kept, class);
    let (seen, types) = match policy::marked::held_unread(state, kept, class).plugins {
        Plugins::Visible => (Seen::Visible, types()),
        Plugins::Hidden => (Seen::Hidden, Vec::new()),
        Plugins::Own => {
            let mut by = policy::marked::kept_by(state, kept, class);
            let any = !by.is_empty();
            by.retain(|kind| kind.split_once('/').is_none_or(|(id, _)| id != plugin));
            match any && by.is_empty() {
                true => (Seen::Visible, types()),
                false => (Seen::Own, by),
            }
        }
    };
    Ruled { seen, types }
}

pub(crate) fn shut_to_plugins(state: &State, plugin: &str, kept: &Kept) -> bool {
    policy::floor(policy::class_unread(state, kept)).plugins != Plugins::Visible
        || ruled_for(state, plugin, kept).seen != Seen::Visible
}

pub(crate) fn doc_reached(state: &State, record: &Installed, kept: &Kept) -> bool {
    doc_within(state, record, kept, "docs.read")
}

pub(crate) fn doc_writable(state: &State, record: &Installed, kept: &Kept) -> bool {
    doc_within(state, record, kept, "docs.write")
}

pub(crate) fn doc_within(state: &State, record: &Installed, kept: &Kept, permission: &str) -> bool {
    let held_back = held_back(record, || put_away(state, kept));
    doc_judged(state, record, kept, permission, held_back)
}

pub(crate) fn put_away(state: &State, kept: &Kept) -> bool {
    state.shut(kept.id) || state.held_away(kept)
}

// Never asked for one let see them anyway: to tell a document is put away may walk every task.
pub(crate) fn held_back(record: &Installed, away: impl FnOnce() -> bool) -> bool {
    !unlocks(record) && away()
}

pub(crate) fn doc_judged(
    state: &State,
    record: &Installed,
    kept: &Kept,
    permission: &str,
    held_back: bool,
) -> bool {
    Place::of(state, record, kept, permission, held_back).is_reached(record, permission)
}

/// Where a document is and who the person lets see it, apart from what a plugin was granted.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Place {
    folders: Vec<String>,
    root: Option<Root>,
    held_back: bool,
    ruled: Ruled,
}

impl Place {
    pub(super) fn of(
        state: &State,
        record: &Installed,
        kept: &Kept,
        permission: &str,
        held_back: bool,
    ) -> Self {
        Self {
            folders: folders_up(state, kept.folder),
            root: reaches_root(record, permission)
                .then(|| own_root(state, kept))
                .flatten(),
            held_back,
            ruled: ruled_for(state, &record.id, kept),
        }
    }

    /// A folder something new would go in, which has no type of its own to be kept by.
    pub(super) fn into(state: &State, folder: Option<FolderId>, held_back: bool) -> Self {
        let of_agents = |at: &FolderId| tisty_core::api::syncing::agents::holds_folder(state, *at);
        Self {
            folders: folders_up(state, folder),
            root: folder.filter(of_agents).map(|_| Root::Agents),
            held_back,
            ruled: Ruled {
                seen: Seen::Visible,
                types: Vec::new(),
            },
        }
    }

    /// The same place, were the folder of assistants one more.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub(super) fn of_any(self) -> Self {
        Self { root: None, ..self }
    }

    /// A document of that type when there is none yet, by what the person says of the type.
    pub(super) fn of_type(state: &State, class: &str) -> Self {
        let seen = match policy::of(state, class).plugins {
            Plugins::Visible => Seen::Visible,
            Plugins::Own => Seen::Own,
            Plugins::Hidden => Seen::Hidden,
        };
        Self {
            folders: Vec::new(),
            root: None,
            held_back: false,
            ruled: Ruled {
                seen,
                types: vec![class.to_owned()],
            },
        }
    }

    /// The folder itself, which may be one the person put away.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub(super) fn of_folder(
        state: &State,
        record: &Installed,
        (folder, held_back): (FolderId, bool),
        permission: &str,
    ) -> Self {
        let into = Self::into(state, Some(folder), held_back);
        let root = into.root.filter(|_| reaches_root(record, permission));
        Self { root, ..into }
    }

    /// What is in those folders of AGENTS, whichever document it is.
    pub(super) fn in_agents(folders: Vec<String>) -> Self {
        Self {
            folders,
            root: Some(Root::Agents),
            held_back: false,
            ruled: Ruled {
                seen: Seen::Visible,
                types: Vec::new(),
            },
        }
    }

    pub(super) fn is_reached(&self, record: &Installed, permission: &str) -> bool {
        let place = Target::Doc {
            folders: &self.folders,
            root: self.root,
            held_back: self.held_back,
            kind: self.ruled.kind(),
        };
        reaches(record, permission, place)
    }
}

// Asked each time of the folders as they stand: a folder someone names AGENTS is not one, and the ids are this computer's.
fn own_root(state: &State, kept: &Kept) -> Option<Root> {
    tisty_core::api::syncing::agents::holds(state, kept).then_some(Root::Agents)
}

pub(crate) fn kept_from_plugins(root: &Path, state: &State, plugin: &str, kept: &Kept) -> bool {
    shut_to_plugins(state, plugin, kept)
        || tisty_core::api::syncing::agents::owns(root, state, kept)
}

pub(crate) fn tag_reached(state: &State, record: &Installed, tag: &str) -> bool {
    let wears = |tags: &[tisty_core::Tag]| tags.iter().any(|one| one.as_str() == tag);
    let on_a_task = |task: &Task| wears(&task.tags) && task_reached(record, task);
    let on_a_doc = |kept: &Kept| {
        wears(&kept.tags)
            && state.doc_in_sight(kept)
            && match state.of_a_task(kept) {
                Some(task) => page_reached(state, record, kept, task),
                None => doc_reached(state, record, kept),
            }
    };
    state.tasks.values().any(on_a_task) || state.docs.values().any(on_a_doc)
}

pub(crate) fn page_reached(
    state: &State,
    record: &Installed,
    kept: &Kept,
    task: tisty_core::TaskId,
) -> bool {
    state
        .tasks
        .get(&task)
        .is_some_and(|task| task_reached(record, task))
        && doc_judged(state, record, kept, "docs.read", state.shut(kept.id))
}
