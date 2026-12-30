//! An agent running, from the moment it starts until nothing it started is left.

use std::io::{BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::agents::{Familiar, OF_ANOTHER_SESSION};
use crate::talk::{Errand, State, Talk, Why};
use crate::wire;

const LOOKED_AFTER: Duration = Duration::from_millis(50);
const LAST_WORDS: Duration = Duration::from_millis(500);
/// What waits to be read by the agent at once. Past it the agent is not reading, and what it asks would pile up here.
const UNREAD_AT_MOST: usize = 128 * 1024 * 1024;

/// How long each step of beginning and of ending may take.
#[derive(Debug, Clone, Copy)]
pub struct Patience {
    pub begins: Duration,
    pub stops: Duration,
    /// How long an agent told to stop goes on being waited for, before it is ended for not doing it.
    pub obeys: Duration,
    pub says_goodbye: Duration,
    pub leaves: Duration,
}

impl Default for Patience {
    fn default() -> Self {
        Self {
            begins: Duration::from_secs(60),
            stops: Duration::from_secs(2),
            obeys: Duration::from_secs(20),
            says_goodbye: Duration::from_secs(1),
            leaves: Duration::from_secs(3),
        }
    }
}

/// Holds an agent and all it starts. Dropping it ends every one of them, whether the agent itself is still there or not,
/// and comes back once they are gone. The end of Tisty, however it comes, does the same.
pub trait Leash: Send {
    /// Whether the agent ended, asked in a way that leaves what this needs to end the rest.
    fn is_over(&self, agent: &mut Child) -> bool {
        !matches!(agent.try_wait(), Ok(None))
    }
}

/// An agent already held, before it ran a single line of its own.
pub struct Held {
    pub child: Child,
    pub leash: Box<dyn Leash>,
}

pub struct Opening {
    pub knows: &'static [Familiar],
    /// The very file to run, which the person named, and never a plugin.
    pub program: PathBuf,
    /// Each goes as it is: nothing reads them on the way.
    pub args: Vec<String>,
    /// Where it starts, empty and Tisty's: a script of Windows looks for its programs first where it starts.
    pub room: PathBuf,
    pub errand: Errand,
    pub patience: Patience,
}

pub type Begin<'a> = &'a dyn Fn(Command) -> std::io::Result<Held>;
pub type Tell = Box<dyn Fn() + Send + Sync>;

struct Shared {
    talk: Mutex<Talk>,
    turned: Condvar,
    says: Mutex<Option<Sender<String>>>,
    unread: AtomicUsize,
    ended: Mutex<bool>,
    ends: Condvar,
    news: SyncSender<()>,
}

fn held<T>(one: &Mutex<T>) -> MutexGuard<'_, T> {
    one.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    fn with<T>(&self, turn: impl FnOnce(&mut Talk) -> T) -> T {
        let mut talk = held(&self.talk);
        let told = turn(&mut talk);
        // Sent with the talk held, so the lines leave in the order they were written.
        for line in talk.to_send() {
            let unread = self.unread.fetch_add(line.len(), Ordering::Relaxed) + line.len();
            if unread > UNREAD_AT_MOST {
                talk.over(Why::Deaf);
                break;
            }
            if let Some(says) = &*held(&self.says) {
                let _ = says.send(line);
            }
        }
        drop(talk);
        self.turned.notify_all();
        // One that waits already tells of this too.
        let _ = self.news.try_send(());
        told
    }

    fn until(&self, within: Duration, ready: impl Fn(&Talk) -> bool) {
        let talk = held(&self.talk);
        let _ = self
            .turned
            .wait_timeout_while(talk, within, |talk| !ready(talk) && !closed(talk));
    }

    // Its last word: with no more to hear, an agent leaves by itself.
    fn hush(&self) {
        held(&self.says).take();
    }
}

fn closed(talk: &Talk) -> bool {
    matches!(talk.state(), State::Closed(_))
}

/// A conversation with an agent that runs. Dropping it ends the agent at once, with no goodbye.
pub struct Open {
    shared: Arc<Shared>,
    patience: Patience,
    end: Sender<()>,
}

impl Open {
    pub fn begin(opening: Opening, begin: Begin<'_>, tell: Tell) -> std::io::Result<Self> {
        let Opening {
            knows,
            program,
            args,
            room,
            errand,
            patience,
        } = opening;
        let mut command = Command::new(program);
        command
            .args(args)
            .current_dir(room)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for name in OF_ANOTHER_SESSION {
            command.env_remove(name);
        }
        let Held { mut child, leash } = begin(command)?;
        let (says, to_say) = channel::<String>();
        let (news, to_tell) = sync_channel(1);
        // On a thread of its own, so whoever is told may do anything, closing it included.
        std::thread::spawn(move || {
            for () in to_tell {
                tell();
            }
        });
        let shared = Arc::new(Shared {
            talk: Mutex::new(Talk::begin(knows, errand)),
            turned: Condvar::new(),
            says: Mutex::new(Some(says)),
            ended: Mutex::new(false),
            ends: Condvar::new(),
            unread: AtomicUsize::new(0),
            news,
        });
        if let Some(mut into) = child.stdin.take() {
            let shared = Arc::downgrade(&shared);
            std::thread::spawn(move || {
                for line in to_say {
                    let sent = into.write_all(line.as_bytes()).and_then(|()| into.flush());
                    let Some(shared) = shared.upgrade().filter(|_| sent.is_ok()) else {
                        break;
                    };
                    shared.unread.fetch_sub(line.len(), Ordering::Relaxed);
                }
            });
        }
        let (quiet, all_heard) = channel();
        if let Some(from) = child.stdout.take() {
            let shared = Arc::clone(&shared);
            std::thread::spawn(move || {
                heard(from, &shared);
                let _ = quiet.send(());
            });
        }
        // Read to its end and let go: with nobody to read it the agent stops midway, and it names the session.
        if let Some(mut from) = child.stderr.take() {
            std::thread::spawn(move || {
                let _ = std::io::copy(&mut from, &mut std::io::sink());
            });
        }
        shared.with(|_| ());
        let (end, told_to_end) = channel();
        let keeper = Keeper {
            child,
            leash: Some(leash),
            shared: Arc::clone(&shared),
            all_heard,
        };
        std::thread::spawn(move || keeper.keep(&told_to_end, patience));
        Ok(Self {
            shared,
            patience,
            end,
        })
    }

    /// Reads it, or has it do something. What it leaves to send goes out as this ends.
    pub fn with<T>(&self, turn: impl FnOnce(&mut Talk) -> T) -> T {
        self.shared.with(turn)
    }

    pub fn read<T>(&self, look: impl FnOnce(&Talk) -> T) -> T {
        look(&held(&self.shared.talk))
    }

    /// Ends it in good manners, and by force past its time. Once back, nothing it started is left. Blocks while it does.
    pub fn close(&self) {
        self.with(Talk::leave);
        let still = |talk: &Talk| !matches!(talk.state(), State::Working | State::Asking);
        self.shared.until(self.patience.stops, still);
        if self.with(Talk::goodbye) {
            self.shared
                .until(self.patience.says_goodbye, |talk| !talk.waits_for_goodbye());
        }
        self.with(|talk| talk.over(Why::Done));
        self.wait();
    }

    /// Ends it now, with no goodbye and without waiting for it.
    pub fn end(&self) {
        let _ = self.end.send(());
    }

    /// Until the agent and all it started are gone.
    pub fn wait(&self) {
        let mut ended = held(&self.shared.ended);
        while !*ended {
            ended = self
                .shared
                .ends
                .wait(ended)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    pub fn is_running(&self) -> bool {
        !*held(&self.shared.ended)
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        self.end();
    }
}

fn heard(from: impl Read, shared: &Shared) {
    let mut from = BufReader::new(from);
    let mut line = Vec::new();
    loop {
        match wire::next_line(&mut from, &mut line) {
            // Read before the talk is held, for a long one takes its time and others wait to look.
            Ok(true) => match wire::read(&line) {
                Ok(Some(heard)) => shared.with(|talk| talk.hear(heard)),
                Ok(None) => {}
                Err(wire::Unreadable) => {
                    return shared.with(|talk| talk.over(Why::Unreadable));
                }
            },
            // With nothing more to come from it, it is gone even if it stays; nor is there a way back from a line with no end.
            Ok(false) | Err(_) => return shared.with(|talk| talk.over(Why::Gone)),
        }
    }
}

struct Keeper {
    child: Child,
    leash: Option<Box<dyn Leash>>,
    shared: Arc<Shared>,
    all_heard: Receiver<()>,
}

impl Keeper {
    fn keep(mut self, told_to_end: &Receiver<()>, patience: Patience) {
        let began = Instant::now();
        let mut told_to_stop: Option<Instant> = None;
        let mut leaving: Option<Instant> = None;
        loop {
            match told_to_end.recv_timeout(LOOKED_AFTER) {
                Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            let leash = self.leash.as_ref();
            if leash.is_none_or(|leash| leash.is_over(&mut self.child)) {
                break;
            }
            let (state, stopping) = {
                let talk = held(&self.shared.talk);
                (talk.state(), talk.is_stopping())
            };
            told_to_stop = stopping.then(|| told_to_stop.unwrap_or_else(Instant::now));
            if told_to_stop.is_some_and(|since| since.elapsed() >= patience.obeys) {
                self.shared.with(|talk| talk.over(Why::Deaf));
                break;
            }
            match (state, leaving) {
                (State::Closed(_), None) => {
                    self.shared.hush();
                    leaving = Some(Instant::now());
                }
                (_, Some(since)) if since.elapsed() >= patience.leaves => break,
                (State::Opening, _) if began.elapsed() >= patience.begins => {
                    self.shared.with(|talk| talk.over(Why::Silent));
                }
                _ => {}
            }
        }
        // Dropped here, and its `Drop` does the ending, so not even a panic above leaves the agent behind.
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        // The leash first, for all of them end at once; what is left of the agent itself after.
        self.leash.take();
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.shared.hush();
        // One that says why it leaves and leaves at once is heard first.
        let _ = self.all_heard.recv_timeout(LAST_WORDS);
        held(&self.shared.talk).over(Why::Gone);
        *held(&self.shared.ended) = true;
        self.shared.ends.notify_all();
        self.shared.with(|_| ());
    }
}

#[cfg(test)]
#[path = "open_test.rs"]
mod tests;
