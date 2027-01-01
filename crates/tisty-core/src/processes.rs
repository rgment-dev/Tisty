use std::io::{Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tisty_platform::{Current, Processes};
pub use tisty_platform::{Tie, Tied};

pub(crate) const SAID_AT_MOST: usize = 64 * 1024;
pub(crate) const POLL: Duration = Duration::from_millis(20);
const SAID_AFTER: Duration = Duration::from_secs(1);
pub const AFTER_END: Duration = Duration::from_millis(800);
/// How long what a program left may hold its output and write nothing before nobody waits for it.
pub(crate) const SILENT_AT_MOST: Duration = Duration::from_secs(5);
const FELL_WITHIN: Duration = Duration::from_millis(700);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    pub code: Option<i32>,
    pub said: String,
    pub said_more: bool,
    pub timed_out: bool,
    pub took: Duration,
}

pub struct Started {
    pub command: Command,
    pub heard: Vec<u8>,
    pub timeout: Duration,
    pub asked_at: Instant,
}

/// Why a program gave no answer.
#[derive(Debug)]
pub enum NotRan {
    Unstarted(std::io::Error),
    /// It had started, so it was ended at once: it may have done something already.
    Untied(std::io::Error),
}

pub fn run(started: Started) -> Result<Ran, NotRan> {
    ran(started, None, Flow::Dropped).map(|(ran, _)| ran)
}

/// What a run is held by, beside its time.
pub struct Held<'a> {
    /// Ends the whole tree as soon as it says so.
    pub stopped: &'a dyn Fn() -> bool,
    /// Ties the child as it starts, so nothing it started outlives it. One that cannot be tied does not run.
    pub tied: &'a dyn Fn(&Child) -> std::io::Result<Tied>,
    /// Whether what it leaves running goes on when it ends by itself. Cut short, it always takes all with it. Nobody stays
    /// to read that, so what it writes to its output is dropped from the start.
    pub lets_go: bool,
}

pub fn run_held(started: Started, held: Held<'_>) -> Result<Ran, NotRan> {
    ran(started, Some(held), Flow::Dropped).map(|(ran, _)| ran)
}

/// What a program wrote to its output, up to what was asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Output {
    pub bytes: Vec<u8>,
    pub more: bool,
}

/// As `run_held`, and its output comes back too.
pub fn run_read(started: Started, held: Held<'_>, at_most: usize) -> Result<(Ran, Output), NotRan> {
    ran(started, Some(held), Flow::Read(at_most))
}

/// Where a caller's own words come from and where what the program says goes.
pub struct Ends {
    pub input: Box<dyn Read + Send>,
    pub output: Box<dyn Write + Send>,
    pub errors: Box<dyn Write + Send>,
}

/// As `run_held`, between whoever called this program and the one it runs: what goes in and what comes out passes
/// as it is, and none of it is kept.
pub fn run_through(
    command: Command,
    timeout: Duration,
    asked_at: Instant,
    held: Held<'_>,
    ends: Ends,
) -> Result<Ran, NotRan> {
    let started = Started {
        command,
        heard: Vec::new(),
        timeout,
        asked_at,
    };
    ran(started, Some(held), Flow::Through(ends)).map(|(ran, _)| ran)
}

enum Flow {
    Dropped,
    Read(usize),
    Through(Ends),
}

/// Keeps what is written to it up to a limit, and says whether there was more.
#[derive(Clone)]
pub(crate) struct Sink {
    said: Arc<Mutex<Vec<u8>>>,
    at_most: usize,
}

impl Sink {
    pub(crate) fn of(at_most: usize) -> Self {
        Self {
            said: Arc::default(),
            at_most,
        }
    }

    /// `ran`, with what was written here as the program's own words.
    pub(crate) fn said(&self, ran: Ran) -> Ran {
        let told = self.told();
        Ran {
            said: String::from_utf8_lossy(&told.bytes).trim().to_string(),
            said_more: told.more,
            ..ran
        }
    }

    pub(crate) fn told(&self) -> Output {
        let mut bytes = self.said.lock().map(|one| one.clone()).unwrap_or_default();
        let more = bytes.len() > self.at_most;
        bytes.truncate(self.at_most);
        Output { bytes, more }
    }
}

impl Write for Sink {
    fn write(&mut self, chunk: &[u8]) -> std::io::Result<usize> {
        if let Ok(mut said) = self.said.lock() {
            let room = (self.at_most + 1).saturating_sub(said.len());
            said.extend_from_slice(&chunk[..chunk.len().min(room)]);
        }
        Ok(chunk.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// How the reading of what a program writes goes.
#[derive(Clone)]
struct Pouring {
    /// One word from each of its streams, once it ends.
    tell: Sender<()>,
    /// How many are now being handed to whoever called.
    handing: Arc<AtomicUsize>,
    last: Arc<Mutex<Instant>>,
}

impl Pouring {
    fn silent(&self) -> Duration {
        match self.handing.load(Ordering::SeqCst) {
            0 => self.last.lock().map_or(Duration::MAX, |one| one.elapsed()),
            _ => Duration::ZERO,
        }
    }
}

// Read to its end past what is kept, or past whoever stopped listening: a program whose pipe closes under it breaks off
// midway.
fn poured(
    from: Option<impl Read + Send + 'static>,
    mut into: impl Write + Send + 'static,
    pouring: &Pouring,
) {
    let Some(mut from) = from else {
        return;
    };
    let pouring = pouring.clone();
    std::thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        let mut listening = true;
        while let Ok(read @ 1..) = from.read(&mut chunk) {
            pouring.handing.fetch_add(1, Ordering::SeqCst);
            listening = listening
                && into
                    .write_all(&chunk[..read])
                    .and_then(|()| into.flush())
                    .is_ok();
            if let Ok(mut last) = pouring.last.lock() {
                *last = Instant::now();
            }
            pouring.handing.fetch_sub(1, Ordering::SeqCst);
        }
        let _ = pouring.tell.send(());
    });
}

// As it comes, never once it is whole: whoever called may go on talking with the program.
fn handed_on(mut from: Box<dyn Read + Send>, mut into: ChildStdin) {
    std::thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        while let Ok(read @ 1..) = from.read(&mut chunk) {
            if into.write_all(&chunk[..read]).is_err() {
                return;
            }
        }
    });
}

fn ran(started: Started, held: Option<Held<'_>>, flow: Flow) -> Result<(Ran, Output), NotRan> {
    let stopped = || held.as_ref().is_some_and(|held| (held.stopped)());
    let Started {
        mut command,
        heard,
        timeout,
        asked_at,
    } = started;
    command
        .stdin(Stdio::piped())
        .stdout(match &flow {
            Flow::Dropped => Stdio::null(),
            Flow::Through(_) if held.as_ref().is_some_and(|held| held.lets_go) => Stdio::null(),
            Flow::Read(_) | Flow::Through(_) => Stdio::piped(),
        })
        .stderr(Stdio::piped());
    Current.alone(&mut command);
    let began = Instant::now();
    let mut child = command.spawn().map_err(NotRan::Unstarted)?;
    let tied = match held.as_ref().map(|held| (held.tied)(&child)).transpose() {
        Ok(tied) => tied,
        Err(why) => {
            Current.felled(&mut child);
            return Err(NotRan::Untied(why));
        }
    };
    let heeded = !matches!(flow, Flow::Dropped);
    let errors = Sink::of(SAID_AT_MOST);
    let output = Sink::of(match flow {
        Flow::Read(at_most) => at_most,
        Flow::Dropped | Flow::Through(_) => 0,
    });
    let ends = match flow {
        Flow::Through(ends) => ends,
        Flow::Dropped | Flow::Read(_) => Ends {
            input: Box::new(std::io::Cursor::new(heard)),
            output: Box::new(output.clone()),
            errors: Box::new(errors.clone()),
        },
    };
    if let Some(into) = child.stdin.take() {
        handed_on(ends.input, into);
    }
    let (tell, ended) = std::sync::mpsc::channel::<()>();
    let pouring = Pouring {
        tell,
        handing: Arc::default(),
        last: Arc::new(Mutex::new(began)),
    };
    let streams = usize::from(child.stdout.is_some()) + usize::from(child.stderr.is_some());
    let mut closed = 0;
    poured(child.stdout.take(), ends.output, &pouring);
    poured(child.stderr.take(), ends.errors, &pouring);
    let mut timed_out = false;
    let mut cut = false;
    let mut tied = Some(tied);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            // Whoever reads its output waits for every holder of the pipe, so the tree must end before the answer.
            Ok(None) if asked_at.elapsed() >= timeout || stopped() => {
                cut = true;
                timed_out = asked_at.elapsed() >= timeout;
                let tied = tied.take().flatten();
                let (felled, done) = std::sync::mpsc::channel::<()>();
                std::thread::spawn(move || {
                    let mut child = child;
                    let held = tied.is_some();
                    drop(tied);
                    match held {
                        true => {
                            let _ = child.kill();
                            let _ = child.wait();
                        }
                        false => Current.felled(&mut child),
                    }
                    let _ = felled.send(());
                });
                let _ = done.recv_timeout(FELL_WITHIN);
                break None;
            }
            Ok(None) => std::thread::sleep(POLL),
            Err(_) => break None,
        }
    };
    let lets_go = status.is_some() && held.as_ref().is_some_and(|held| held.lets_go);
    let ended_at = Instant::now();
    let took = began.elapsed();
    if status.is_some() && heeded && !lets_go {
        // What it was still writing through, as a `tee`, goes on until it closes its output, falls silent or its time is up.
        while closed < streams && !stopped() {
            let silent = pouring.silent().min(ended_at.elapsed());
            let time = (timeout + AFTER_END).saturating_sub(asked_at.elapsed());
            let left = SILENT_AT_MOST.saturating_sub(silent).min(time);
            if left.is_zero() {
                break;
            }
            closed += usize::from(ended.recv_timeout(left.min(SAID_AFTER)).is_ok());
        }
    }
    match tied.flatten() {
        Some(tied) if lets_go => tied.loosed(),
        tied => drop(tied),
    }
    if !cut {
        let left = timeout.saturating_sub(asked_at.elapsed()) + AFTER_END;
        let until = Instant::now() + left;
        while closed < streams {
            match ended.recv_timeout(SAID_AFTER.min(left)) {
                Ok(()) => closed += 1,
                // Whoever called may read slowly, and what the program wrote before it ended is theirs. With nothing left
                // to hand on, only something that got away from the run still holds its output.
                Err(RecvTimeoutError::Timeout)
                    if pouring.handing.load(Ordering::SeqCst) > 0 && Instant::now() < until => {}
                Err(_) => break,
            }
        }
    }
    let ran = errors.said(Ran {
        code: status.and_then(|it| it.code()),
        said: String::new(),
        said_more: false,
        timed_out,
        took,
    });
    Ok((ran, output.told()))
}

#[cfg(test)]
#[path = "processes_test.rs"]
mod tests;
