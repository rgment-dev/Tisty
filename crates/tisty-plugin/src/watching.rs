use crate::bridge::Method;
use crate::family::Does;

/// What has to move for one that is watched to be read again: the first word of the calls that write it.
pub const TASKS: &str = "tasks";
pub const DOCS: &str = "docs";
pub const LINKS: &str = "links";
pub const STORE: &str = "store";
pub const MIRROR: &str = "mirror";
pub const FILES: &str = "files";
pub const PLACES: &str = "places";
pub const PROCESSES: &str = "processes";
pub const CLOCK: &str = "clock";
pub const DRAFTS: &str = "drafts";
pub const REVIEWS: &str = "reviews";
pub const HISTORY: &str = "history";
pub const SETTINGS: &str = "settings";
pub const SYNC: &str = "sync";
/// What the plugin itself may read: it wakes all it watches.
pub const REACH: &str = "reach";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watched {
    pub wakes: Vec<&'static str>,
    /// Told only what came since, as it never loses nor moves what it already said.
    pub grows: bool,
}

/// How a call is watched, or nothing when it reaches past Tisty, asks the person or changes something.
/// One of the next minor is watched for being a read: nobody has to name it here.
pub fn watched(method: Method) -> Option<Watched> {
    let wakes = match method {
        Method::Next(door) => {
            let area = door.name.split_once('.')?.0;
            if door.does != Does::Reads || door.outside || area == "live" {
                return None;
            }
            let mut wakes = vec![area];
            wakes.extend([TASKS, DOCS].into_iter().filter(|one| *one != area));
            if door.name == "reviews.list" {
                wakes.push(MIRROR);
            }
            return Some(Watched {
                wakes,
                grows: door.grows,
            });
        }
        Method::TasksList
        | Method::TasksGet
        | Method::TasksListLists
        | Method::TasksSearch
        | Method::TasksListRecords
        | Method::TasksListNotes
        | Method::DocsList
        | Method::DocsGet
        | Method::DocsListFolders
        | Method::DocsSearch
        | Method::DocsListBlocks
        | Method::DocsListEntries
        | Method::DocsDraw => vec![TASKS, DOCS],
        Method::LinksGetNetwork | Method::LinksGetCard => vec![LINKS, TASKS, DOCS],
        Method::StoreGet | Method::StoreList => vec![STORE],
        Method::SettingsGet => vec![SETTINGS],
        Method::SyncCheck => vec![SYNC],
        _ => return None,
    };
    Some(Watched {
        wakes,
        grows: false,
    })
}

#[cfg(feature = "contract")]
/// The same by the name of the call, for whoever tells of it before Tisty has what answers it.
pub fn may_be_watched(name: &str) -> bool {
    let method = Method::named(name).or_else(|| crate::family::door(name).map(Method::Next));
    method.and_then(watched).is_some()
}

#[cfg(all(test, feature = "contract"))]
#[path = "watching_test.rs"]
mod tests;
