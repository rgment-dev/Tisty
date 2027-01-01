use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tisty_plugin::api::NEXT;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::{Fault, MOST_RUNNING_EACH, Refused};
use tisty_plugin::family::Does;

// Calls running at once, for one plugin and for all: past them a write waits, and so does a read once the next minor is
// served. Until then a read is refused as busy.
// Provisional until measured on a VM with the five officials loaded.
pub const MOST_RUNNING: usize = 16;
const LONGEST_CALL: usize = 64;
pub const MOST_EARLY: usize = 64;

// Over what any save of Tisty's takes. With the while of the tasks added, still under the 30 seconds closing Tisty waits.
const PATIENCE: Duration = Duration::from_secs(10);
const AGAIN: Duration = Duration::from_millis(100);
const AGAIN_AT_MOST: Duration = Duration::from_secs(1);
// Past the longest the window gives a read, which tells the plugin so and stops it here before this is over.
const READING: Duration = Duration::from_secs(40);
const READ_AGAIN: Duration = Duration::from_millis(25);

type Key = (String, String);

#[derive(Default)]
struct Places {
    running: HashMap<Key, Arc<AtomicBool>>,
    // Those of them that wait on the person, who may take a day: they take no place from the rest.
    aside: HashSet<Key>,
    // The writes that found no place, first come first served: the next place is theirs, and no read takes it.
    lined: VecDeque<Key>,
}

impl Places {
    fn of(&self, plugin: &str) -> usize {
        let taking = self.running.keys().filter(|one| !self.aside.contains(*one));
        taking.filter(|(one, _)| one == plugin).count()
    }

    fn taken(&self) -> usize {
        self.running.len() - self.aside.len()
    }

    fn free_for(&self, key: &Key) -> bool {
        let ahead: Vec<&str> = self
            .lined
            .iter()
            .take_while(|one| *one != key)
            .map(|(plugin, _)| plugin.as_str())
            .collect();
        let its = ahead.iter().filter(|one| **one == key.0).count();
        let others = ahead
            .iter()
            .filter(|one| self.of(one) < MOST_RUNNING_EACH)
            .count();
        self.of(&key.0) + its < MOST_RUNNING_EACH && self.taken() + others < MOST_RUNNING
    }
}

fn open(places: &Mutex<Places>) -> MutexGuard<'_, Places> {
    places.lock().unwrap_or_else(PoisonError::into_inner)
}

// Each call running, by plugin and by the call's own token, so the window can stop one it stopped waiting for.
#[derive(Default)]
pub struct Calls {
    places: Arc<Mutex<Places>>,
    // Stopped before they got here, or between two tries: the window's two words may arrive in either order.
    early: Mutex<VecDeque<Key>>,
}

impl Calls {
    pub fn begin(&self, plugin: &str, call: &str) -> Result<Ticket, Refused> {
        if call.is_empty() || call.len() > LONGEST_CALL {
            return Err(Refused::Invalid);
        }
        let mut places = open(&self.places);
        let key = (plugin.to_owned(), call.to_owned());
        if places.running.contains_key(&key) {
            return Err(Refused::Invalid);
        }
        if self.early().contains(&key) {
            return Err(Refused::Cancelled);
        }
        if !places.free_for(&key) {
            return Err(Refused::Busy);
        }
        let stop = Arc::new(AtomicBool::new(false));
        places.running.insert(key.clone(), Arc::clone(&stop));
        Ok(Ticket {
            places: Arc::clone(&self.places),
            key,
            stop,
        })
    }

    fn line_up(&self, plugin: &str, call: &str) -> InLine {
        let key = (plugin.to_owned(), call.to_owned());
        open(&self.places).lined.push_back(key.clone());
        InLine {
            places: Arc::clone(&self.places),
            key,
        }
    }

    pub fn cancel(&self, plugin: &str, call: &str) {
        let places = open(&self.places);
        if let Some(stop) = places.running.get(&(plugin.to_owned(), call.to_owned())) {
            stop.store(true, Ordering::Relaxed);
            return;
        }
        if call.len() > LONGEST_CALL {
            return;
        }
        let mut early = self.early();
        if early.len() >= MOST_EARLY {
            early.pop_front();
        }
        early.push_back((plugin.to_owned(), call.to_owned()));
    }

    fn early(&self) -> MutexGuard<'_, VecDeque<Key>> {
        self.early.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(test)]
    pub fn running(&self) -> usize {
        open(&self.places).running.len()
    }
}

// Holds a call's place until the work really ends, whichever way it ends.
pub struct Ticket {
    places: Arc<Mutex<Places>>,
    key: Key,
    stop: Arc<AtomicBool>,
}

impl Ticket {
    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// While it waits on the person it leaves its place to others, and takes it again after, even if one more is running.
    #[cfg_attr(not(tisty_flag = "plugin_api_next"), allow(dead_code))]
    pub fn waits_on_the_person(&self, now: bool) {
        let mut places = open(&self.places);
        match now {
            true => drop(places.aside.insert(self.key.clone())),
            false => drop(places.aside.remove(&self.key)),
        }
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        let mut places = open(&self.places);
        places.running.remove(&self.key);
        places.aside.remove(&self.key);
    }
}

struct InLine {
    places: Arc<Mutex<Places>>,
    key: Key,
}

impl Drop for InLine {
    fn drop(&mut self) {
        open(&self.places).lined.retain(|one| *one != self.key);
    }
}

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
        || crate::plugins::asking::writing::answers(method)
        || crate::plugins::calls::tasks::answers(method)
        || matches!(method, Method::StoreSet | Method::StoreDelete)
}

fn reads(method: Method) -> bool {
    match method {
        Method::Next(door) => door.does == Does::Reads,
        _ => NEXT && READS.contains(&method),
    }
}

/// How long a call waits while Tisty is busy, and whether it is next in line for a place or takes one that is left over.
#[derive(Debug, Clone, Copy)]
pub struct Wait {
    pub until: Instant,
    pub lined: bool,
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
    let paced = crate::plugins::calls::tasks::answers(method) || method == Method::DocsMoveEntry;
    let pace = paced.then_some(crate::plugins::kept::pace::A_WHILE);
    waits(method).then(|| Wait {
        until: Instant::now() + PATIENCE + pace.unwrap_or_default(),
        lined: true,
    })
}

/// Makes it again while Tisty is busy, since a write told so wrote nothing. Between two tries it holds no place.
pub async fn until_free<T, Work>(
    calls: &Calls,
    (plugin, call): (&str, &str),
    wait: Option<Wait>,
    make: impl Fn(Ticket) -> Work,
) -> Result<T, Fault>
where
    Work: Future<Output = Result<T, Fault>>,
{
    let mut line = None;
    let mut rest = AGAIN;
    loop {
        let (busy, pause) = match calls.begin(plugin, call) {
            Ok(ticket) => {
                line = None;
                match make(ticket).await {
                    Err(fault) if fault.why == Refused::Busy => {
                        rest = (rest * 2).min(AGAIN_AT_MOST);
                        (fault, rest)
                    }
                    ended => return ended,
                }
            }
            Err(Refused::Busy) => {
                let lined = wait.is_some_and(|wait| wait.lined);
                if lined && line.is_none() {
                    line = Some(calls.line_up(plugin, call));
                }
                (Refused::Busy.into(), if lined { AGAIN } else { READ_AGAIN })
            }
            Err(why) => return Err(why.into()),
        };
        if wait.is_none_or(|wait| Instant::now() + pause > wait.until) {
            return Err(busy);
        }
        tokio::time::sleep(pause).await;
    }
}

#[cfg(test)]
#[path = "plugin_bridge_calls_test.rs"]
mod tests;
