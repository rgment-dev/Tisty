//! Hears that something changed inside a folder, on any system: from the system where it says so, and by looking in
//! rounds where it does not. It never says what changed.

use std::hash::{BuildHasher, RandomState};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use notify::event::ModifyKind;
use notify::{ErrorKind, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use crate::{Current, FileIdentity, FolderNotices};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    /// From here on nothing is missed: what was read before may already be old.
    Standing,
    /// Something changed, or the folder itself went away or came back.
    Changed,
}

/// Which paths count, given from the folder watched. One left out is never heard of, nor what lies below it.
pub type Counts = dyn Fn(&Path) -> bool + Send + Sync;

/// Heard of until it is dropped.
pub struct Watch {
    over: Arc<AtomicBool>,
    says: Sender<Said>,
}

impl Drop for Watch {
    // It never waits for the thread, which may be held by a share that stopped answering.
    fn drop(&mut self) {
        self.over.store(true, Ordering::Release);
        let _ = self.says.send(Said::Over);
    }
}

/// The folder may be missing: it is heard of once it is there. While `may` says no, nothing touches the disk for it.
pub fn watch(
    at: &Path,
    may: impl Fn() -> bool + Send + 'static,
    counts: impl Fn(&Path) -> bool + Send + Sync + 'static,
    hears: impl FnMut(Heard) + Send + 'static,
) -> io::Result<Watch> {
    let asks = (may, |at: &Path| Current.gives_notice(at));
    paced(at, PACE, asks, counts, hears)
}

#[derive(Debug, Clone, Copy)]
struct Pace {
    /// How long it must be still before it is told.
    calm: Duration,
    /// How long it may go on changing without a word.
    longest: Duration,
    /// Between two looks, where the system says nothing.
    round: Duration,
    /// Between two looks where it does, in case it missed something, and the longest a slow folder waits for one.
    slowest: Duration,
    /// Between two looks at whether the folder is still the same one.
    same: Duration,
}

const PACE: Pace = Pace {
    calm: Duration::from_secs(2),
    longest: Duration::from_secs(30),
    round: Duration::from_secs(30),
    slowest: Duration::from_secs(10 * 60),
    same: Duration::from_secs(30),
};

impl Pace {
    /// Looking takes a hundredth of the time, or a tenth of it where the folder is so slow that it would wait too long.
    fn next_look(&self, noticed: bool, took: Duration) -> Duration {
        let least = if noticed { self.slowest } else { self.round };
        least.max((took * 100).min(self.slowest)).max(took * 10)
    }
}

enum Said {
    Stirred,
    /// The folder itself may be another one.
    Moved,
    /// The system gives no more notice of it.
    Fell,
    Over,
}

fn paced(
    at: &Path,
    pace: Pace,
    (may, noticed): (
        impl Fn() -> bool + Send + 'static,
        impl Fn(&Path) -> bool + Send + 'static,
    ),
    counts: impl Fn(&Path) -> bool + Send + Sync + 'static,
    hears: impl FnMut(Heard) + Send + 'static,
) -> io::Result<Watch> {
    let over = Arc::new(AtomicBool::new(false));
    let (says, said) = channel();
    let mut watching = Watching {
        at: at.to_path_buf(),
        pace,
        may: Box::new(may),
        noticed: Box::new(noticed),
        counts: Arc::new(counts),
        hears: Box::new(hears),
        over: over.clone(),
        says: says.clone(),
        waiting: Arc::default(),
        hashes: RandomState::new(),
        stands: None,
        stood: false,
        stir: Stir::default(),
        same_at: Instant::now(),
    };
    std::thread::Builder::new()
        .name("folder-watch".into())
        .spawn(move || watching.run(&said))?;
    Ok(Watch { over, says })
}

#[derive(Default)]
struct Stir(Option<(Instant, Instant)>);

impl Stir {
    fn stirred(&mut self, now: Instant) {
        let first = self.0.map_or(now, |(first, _)| first);
        self.0 = Some((first, now));
    }

    fn told_at(&self, pace: &Pace) -> Option<Instant> {
        self.0
            .map(|(first, last)| (last + pace.calm).min(first + pace.longest))
    }
}

struct Which {
    real: PathBuf,
    twin: Option<String>,
}

impl Which {
    fn at(at: &Path) -> Option<Self> {
        let real = at.canonicalize().ok().filter(|real| real.is_dir())?;
        let twin = Current.told_apart(&real);
        Some(Self { real, twin })
    }

    // Far file systems give a folder another index as they please, and any may fail to give one for a moment.
    fn same(&self, now: &Self, noticed: bool) -> bool {
        let apart = matches!((&self.twin, &now.twin), (Some(was), Some(is)) if was != is);
        self.real == now.real && !(noticed && apart)
    }
}

struct Standing {
    which: Which,
    notices: Option<RecommendedWatcher>,
    print: Option<u64>,
    /// When the last look began, and how long it took.
    seen: Instant,
    took: Duration,
    look_at: Instant,
}

struct Watching {
    at: PathBuf,
    pace: Pace,
    may: Box<dyn Fn() -> bool + Send>,
    noticed: Box<dyn Fn(&Path) -> bool + Send>,
    counts: Arc<Counts>,
    hears: Box<dyn FnMut(Heard) + Send>,
    over: Arc<AtomicBool>,
    says: Sender<Said>,
    /// Whether a word of the system is already on its way: a thousand changes send one.
    waiting: Arc<AtomicBool>,
    hashes: RandomState,
    stands: Option<Standing>,
    stood: bool,
    stir: Stir,
    same_at: Instant,
}

impl Watching {
    fn run(&mut self, said: &Receiver<Said>) {
        self.settle();
        loop {
            match said.recv_timeout(self.rests()) {
                Ok(Said::Over) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(Said::Stirred) => {
                    self.waiting.store(false, Ordering::Release);
                    self.stir.stirred(Instant::now());
                }
                // What came in its place can look the same to the system, so it stands anew.
                Ok(Said::Moved) => {
                    self.stands = None;
                    self.stir.stirred(Instant::now());
                    self.settle();
                }
                Ok(Said::Fell) => self.falls(),
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.due();
        }
    }

    fn rests(&self) -> Duration {
        let look_at = self.stands.as_ref().map(|one| one.look_at);
        [self.stir.told_at(&self.pace), look_at]
            .into_iter()
            .flatten()
            .fold(self.same_at, Instant::min)
            .saturating_duration_since(Instant::now())
    }

    fn due(&mut self) {
        let passed = |at: Instant| at <= Instant::now();
        if self.stir.told_at(&self.pace).is_some_and(passed) {
            self.catch_up();
            self.stir = Stir::default();
            self.tell(Heard::Changed);
        }
        if passed(self.same_at) {
            self.settle();
        }
        if self.stands.as_ref().is_some_and(|one| passed(one.look_at)) {
            self.look();
        }
    }

    /// Sees what it is about to tell, or the next look would find it and tell it again.
    fn catch_up(&mut self) {
        self.settle();
        let behind = self.stands.as_ref().filter(|one| {
            // Where a look takes long, told twice is better than looking all the time.
            one.notices.is_some() && one.seen.elapsed() >= one.took * 10
        });
        let Some(real) = behind.map(|one| one.which.real.clone()) else {
            return;
        };
        if (self.may)() {
            self.sees(&real);
        }
    }

    /// Whether it is not as it was the last time.
    fn sees(&mut self, real: &Path) -> bool {
        let seen = Instant::now();
        let (print, took) = self.print_of(real);
        let Some(stands) = &mut self.stands else {
            return false;
        };
        stands.look_at = Instant::now() + self.pace.next_look(stands.notices.is_some(), took);
        (stands.seen, stands.took) = (seen, took);
        std::mem::replace(&mut stands.print, print) != print
    }

    fn tell(&mut self, what: Heard) {
        if !self.over.load(Ordering::Acquire) {
            (self.hears)(what);
        }
    }

    /// Stands on the folder that is there now, unless it already does.
    fn settle(&mut self) {
        self.same_at = Instant::now() + self.pace.same;
        if !(self.may)() {
            return;
        }
        let now = Which::at(&self.at);
        let same = match (&self.stands, &now) {
            (Some(stands), Some(now)) => stands.which.same(now, stands.notices.is_some()),
            (stands, now) => stands.is_none() && now.is_none(),
        };
        if !same {
            self.stands = None;
            if let Some(which) = now {
                self.stand(which);
            }
            if self.stood {
                self.stir.stirred(Instant::now());
            } else if self.stands.is_some() {
                self.stood = true;
                self.tell(Heard::Standing);
            }
        }
        self.same_at = Instant::now() + self.pace.same;
    }

    // Listens before it looks, so nothing falls between the two.
    fn stand(&mut self, which: Which) {
        let notices = match (self.noticed)(&which.real) {
            true => self.listens(&which.real),
            false => None,
        };
        let seen = Instant::now();
        let (print, took) = self.print_of(&which.real);
        let look_at = Instant::now() + self.pace.next_look(notices.is_some(), took);
        self.stands = Some(Standing {
            which,
            notices,
            print,
            seen,
            took,
            look_at,
        });
    }

    fn falls(&mut self) {
        if let Some(stands) = &mut self.stands
            && stands.notices.take().is_some()
        {
            stands.look_at = Instant::now();
        }
    }

    fn look(&mut self) {
        let Some(real) = self.stands.as_ref().map(|one| one.which.real.clone()) else {
            return;
        };
        if !(self.may)() {
            if let Some(stands) = &mut self.stands {
                stands.look_at = Instant::now() + self.pace.round;
            }
            return;
        }
        if self.sees(&real) {
            self.stir.stirred(Instant::now());
        }
    }

    fn print_of(&self, real: &Path) -> (Option<u64>, Duration) {
        let began = Instant::now();
        let print = print(real, &*self.counts, &self.hashes, &self.over);
        (print, began.elapsed())
    }

    fn listens(&self, real: &Path) -> Option<RecommendedWatcher> {
        let ear = Ear {
            real: real.to_path_buf(),
            counts: self.counts.clone(),
            waiting: self.waiting.clone(),
            says: self.says.clone(),
        };
        let config = notify::Config::default().with_follow_symlinks(false);
        let mut notices =
            RecommendedWatcher::new(move |one: notify::Result<Event>| ear.hears(one), config)
                .ok()?;
        notices.watch(real, RecursiveMode::Recursive).ok()?;
        Some(notices)
    }
}

struct Ear {
    real: PathBuf,
    counts: Arc<Counts>,
    waiting: Arc<AtomicBool>,
    says: Sender<Said>,
}

impl Ear {
    fn hears(&self, one: notify::Result<Event>) {
        let said = match one {
            Ok(event) => self.said_by(&event),
            Err(why) => Some(match passing(&why) {
                true => Said::Stirred,
                false => Said::Fell,
            }),
        };
        match said {
            Some(Said::Stirred) if self.waiting.swap(true, Ordering::AcqRel) => {}
            Some(said) => {
                let _ = self.says.send(said);
            }
            None => {}
        }
    }

    fn said_by(&self, event: &Event) -> Option<Said> {
        if event.need_rescan() || event.paths.is_empty() {
            return Some(Said::Stirred);
        }
        if matches!(event.kind, EventKind::Access(_)) {
            return None;
        }
        let goes = matches!(
            event.kind,
            EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_))
        );
        if goes && event.paths.contains(&self.real) {
            return Some(Said::Moved);
        }
        if self.waiting.load(Ordering::Acquire) {
            return None;
        }
        // A folder is marked changed when anything in it is, even what does not count: what is in it speaks for itself.
        let only_marked = |at: &Path| !goes && event.kind.is_modify() && at.is_dir();
        event
            .paths
            .iter()
            .any(|at| self.counted(at) && !only_marked(at))
            .then_some(Said::Stirred)
    }

    fn counted(&self, at: &Path) -> bool {
        match at.strip_prefix(&self.real) {
            Ok(inside) if inside.as_os_str().is_empty() => false,
            Ok(inside) => counted(&*self.counts, inside),
            Err(_) => true,
        }
    }
}

// What lies below a path left out is left out too, though only its own name says so.
fn counted(counts: &Counts, inside: &Path) -> bool {
    inside
        .ancestors()
        .filter(|one| !one.as_os_str().is_empty())
        .all(counts)
}

// A folder that went away while it was being heard, or one that will not open, takes nothing from the rest.
fn passing(why: &notify::Error) -> bool {
    match &why.kind {
        ErrorKind::PathNotFound | ErrorKind::WatchNotFound => true,
        ErrorKind::Io(why) => matches!(
            why.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied
        ),
        _ => false,
    }
}

/// How the folder stands by names, sizes and dates, in one number whatever the order it is read in. It opens no file,
/// so one a cloud keeps away stays there, and follows no link. `None` when it could not be read.
fn print(real: &Path, counts: &Counts, hashes: &RandomState, over: &AtomicBool) -> Option<u64> {
    let mut left = vec![PathBuf::new()];
    let mut all = 0_u64;
    while let Some(inside) = left.pop() {
        let read = match std::fs::read_dir(real.join(&inside)) {
            Ok(read) => read,
            Err(_) if inside.as_os_str().is_empty() => return None,
            Err(_) => continue,
        };
        for one in read.flatten() {
            if over.load(Ordering::Acquire) {
                return None;
            }
            let at = inside.join(one.file_name());
            let Ok(told) = one.metadata() else { continue };
            if !counts(&at) {
                continue;
            }
            let stands = (!told.is_dir()).then(|| (told.len(), told.modified().ok()));
            all = all.wrapping_add(hashes.hash_one((&at, stands)));
            if told.is_dir() {
                left.push(at);
            }
        }
    }
    Some(all)
}

#[cfg(test)]
#[path = "watching_test.rs"]
mod tests;
