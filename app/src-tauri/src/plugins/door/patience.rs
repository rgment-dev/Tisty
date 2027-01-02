//! How long each call waits for its turn while Tisty is busy.

use std::time::{Duration, Instant};

use tisty_plugin::bridge::Method;
use tisty_plugin::family::Does;

use crate::plugins::asking::writing;
use crate::plugins::calls::tasks;
use crate::plugins::kept::calls::Wait;
use crate::plugins::kept::pace::A_WHILE;

// Over what any save of Tisty's takes. With the while of the tasks added, still under the 30 seconds closing Tisty waits.
const PATIENCE: Duration = Duration::from_secs(10);
// Past the longest the window gives a read, which tells the plugin so and stops it here before this is over.
const READING: Duration = Duration::from_secs(40);

// Those of 1.0 that change nothing, which wait as those of the next minor do once it is served.
const READS: &[Method] = &[
    Method::TasksList,
    Method::TasksGet,
    Method::TasksListLists,
    Method::TasksSearch,
    Method::TasksListRecords,
    Method::TasksListNotes,
    Method::DocsList,
    Method::DocsListFolders,
    Method::DocsGet,
    Method::DocsListEntries,
    Method::DocsDraw,
    Method::DocsSearch,
    Method::DocsListBlocks,
    Method::LinksGetNetwork,
    Method::LinksGetCard,
    Method::LinksGetFile,
    Method::LinksGetPreview,
    Method::StoreGet,
    Method::StoreList,
    Method::SettingsGet,
    Method::SyncCheck,
    Method::PlatformListWsl,
    Method::LinkedList,
    Method::LinkedGet,
    Method::AgentsCheck,
    Method::AgentsList,
    Method::AgentsGet,
    Method::AgentsGetWaiting,
    Method::AgentsGetReaders,
    Method::AgentsPlanSkill,
    Method::AgentsGetMeters,
    Method::AgentsGetDiff,
    Method::AgentsGetChanges,
    Method::AgentsGetCopy,
    Method::AgentsListDrafts,
    Method::AgentsListHooks,
    Method::AgentsGetHook,
    Method::AgentsListSessions,
];

/// What a person may lose by leaving the page that asked for it.
pub fn waits(method: Method) -> bool {
    // Whatever the next minor adds waits for its turn, a read too.
    matches!(method, Method::Next(_))
        || writing::answers(method)
        || tasks::answers(method)
        || matches!(method, Method::StoreSet | Method::StoreDelete)
}

fn reads(method: Method) -> bool {
    match method {
        Method::Next(door) => door.does == Does::Reads,
        _ => READS.contains(&method),
    }
}

// One past the pace of the tasks waits that while out too: given up sooner, those sent after it would land without it.
pub fn patience(method: Method) -> Option<Wait> {
    if reads(method) {
        let until = Instant::now() + READING;
        return Some(Wait {
            until,
            lined: false,
        });
    }
    let paced = tasks::answers(method) || method == Method::DocsMoveEntry;
    let pace = paced.then_some(A_WHILE);
    waits(method).then(|| Wait {
        until: Instant::now() + PATIENCE + pace.unwrap_or_default(),
        lined: true,
    })
}

#[cfg(test)]
#[path = "patience_test.rs"]
mod tests;
