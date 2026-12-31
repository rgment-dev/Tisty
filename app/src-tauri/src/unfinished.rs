use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::{Duration, Instant};

const LOOKS_EVERY: Duration = Duration::from_millis(10);

/// What the window was asked for and may still write, so leaving waits for that and not for whoever only reads.
#[derive(Default)]
pub struct Unfinished {
    asked: Mutex<Vec<(u64, Option<Arc<Work>>)>>,
    works: Mutex<Vec<Arc<Work>>>,
    named: AtomicU64,
    read_only: AtomicBool,
}

/// What one window is at, and whether the person left it without saving.
struct Work {
    window: String,
    left: AtomicBool,
}

pub static UNFINISHED: Unfinished = Unfinished::new();

#[derive(Clone, Default)]
enum Hand {
    // Nobody said otherwise, so it may be somebody's words.
    #[default]
    Writes,
    Reads,
    Of(Arc<Work>),
}

thread_local! {
    static HAND: RefCell<Hand> = const { RefCell::new(Hand::Writes) };
}

struct Before(Hand);

impl Drop for Before {
    fn drop(&mut self) {
        HAND.set(std::mem::take(&mut self.0));
    }
}

fn as_hand<T>(hand: Hand, work: impl FnOnce() -> T) -> T {
    let _before = Before(HAND.replace(hand));
    work()
}

/// What `work` asks of the session is only to read it: nobody loses a word if Tisty leaves meanwhile.
pub fn only_reads<T>(work: impl FnOnce() -> T) -> T {
    as_hand(Hand::Reads, work)
}

/// Whether the person left the window this thread writes for without saving.
pub fn left() -> bool {
    HAND.with_borrow(|hand| match hand {
        Hand::Of(work) => work.left.load(Ordering::SeqCst),
        _ => false,
    })
}

struct Working<'a>(&'a Unfinished, Arc<Work>);

impl Drop for Working<'_> {
    fn drop(&mut self) {
        locked(&self.0.works).retain(|one| !Arc::ptr_eq(one, &self.1));
    }
}

fn locked<T>(kept: &Mutex<T>) -> MutexGuard<'_, T> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Asked<'a> {
    of: &'a Unfinished,
    name: u64,
}

impl Drop for Asked<'_> {
    fn drop(&mut self) {
        locked(&self.of.asked).retain(|(name, _)| *name != self.name);
    }
}

impl Unfinished {
    const fn new() -> Self {
        Self {
            asked: Mutex::new(Vec::new()),
            works: Mutex::new(Vec::new()),
            named: AtomicU64::new(0),
            read_only: AtomicBool::new(false),
        }
    }

    /// Waited for until it is let go, whatever the person leaves.
    pub fn asked(&self) -> Asked<'_> {
        self.counted(None)
    }

    fn counted(&self, work: Option<Arc<Work>>) -> Asked<'_> {
        let name = self.named.fetch_add(1, Ordering::Relaxed);
        locked(&self.asked).push((name, work));
        Asked { of: self, name }
    }

    /// What `work` writes is of that window: nobody waits for it once the person leaves it without saving.
    pub fn of_window<T>(&self, label: &str, work: impl FnOnce() -> T) -> T {
        let one = Arc::new(Work {
            window: label.to_owned(),
            left: AtomicBool::new(false),
        });
        locked(&self.works).push(Arc::clone(&one));
        let _working = Working(self, Arc::clone(&one));
        as_hand(Hand::Of(one), work)
    }

    /// For as long as this thread goes after the session, unless it is only to read.
    pub fn after(&self) -> Option<Asked<'_>> {
        match HAND.with_borrow(Clone::clone) {
            Hand::Reads => None,
            Hand::Writes => Some(self.asked()),
            Hand::Of(work) => Some(self.counted(Some(work))),
        }
    }

    /// Said with the session just taken, and before what `after` gave is let go: from there on the session itself tells.
    pub fn taken(&self) {
        let reads = HAND.with_borrow(|hand| matches!(hand, Hand::Reads));
        self.read_only.store(reads, Ordering::SeqCst);
    }

    /// The person left that window without saving: nobody waits for what it was still to write.
    pub fn let_go(&self, label: &str) {
        for one in locked(&self.works).iter().filter(|one| one.window == label) {
            one.left.store(true, Ordering::SeqCst);
        }
    }

    /// Whether anything was asked for and is still to be written, whoever has the session.
    #[cfg(all(test, tisty_flag = "plugin_api_next"))]
    pub fn any(&self) -> bool {
        !locked(&self.asked).is_empty()
    }

    fn over<T>(&self, session: &Mutex<T>) -> bool {
        let waited = |(_, work): &(u64, Option<Arc<Work>>)| {
            work.as_ref()
                .is_none_or(|one| !one.left.load(Ordering::SeqCst))
        };
        !locked(&self.asked).iter().any(waited)
            && (self.read_only.load(Ordering::SeqCst)
                || !matches!(session.try_lock(), Err(TryLockError::WouldBlock)))
    }

    /// However long it takes: past this, whatever was asked for before is on the disk.
    pub fn ended<T>(&self, session: &Mutex<T>) {
        while !self.over(session) {
            std::thread::sleep(LOOKS_EVERY);
        }
    }
}

/// The session, for whoever would rather go without it than wait longer: a round can hold it for minutes.
pub fn soon<T>(session: &Mutex<T>, within: Duration) -> Option<MutexGuard<'_, T>> {
    let until = Instant::now() + within;
    loop {
        match session.try_lock() {
            Ok(now) => return Some(now),
            Err(TryLockError::Poisoned(now)) => return Some(now.into_inner()),
            Err(TryLockError::WouldBlock) if Instant::now() < until => {
                std::thread::sleep(LOOKS_EVERY);
            }
            Err(TryLockError::WouldBlock) => return None,
        }
    }
}

#[cfg(test)]
#[path = "unfinished_test.rs"]
mod tests;
