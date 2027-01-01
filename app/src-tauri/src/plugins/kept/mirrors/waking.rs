//! What wakes the round of the mirrors, and who waits for what it does.

use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use tauri::Manager;
use tisty_core::api::syncing::mirror::{Stood, Union};
use tisty_plugin::calls::Refused;
use tisty_plugin::record::Installed;

use super::Mirrored;
use super::going_over::{Tries, busy};
use crate::to_window::ToWindow;
use crate::wiring::agents::Homes;
use crate::{Session, held};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wake {
    /// Something of Tisty's was written, which may have nothing to do with a mirror.
    Stirred,
    /// All is to be looked at: the window came to the front, a file changed or what a plugin may do did.
    Look,
    /// All, and without waiting for calm: somebody waits for it.
    Now,
}

pub struct Mirroring {
    says: Mutex<Sender<Wake>>,
    /// Who waits for the next round, to be told what it did.
    asked: Mutex<Vec<Sender<Vec<Stood>>>>,
    /// When each plugin last asked for one.
    ran: Mutex<BTreeMap<String, Instant>>,
    /// How many times in a row Agents could not go over to its mirrors.
    pub(crate) tries: Tries,
}

impl Mirroring {
    pub fn heard_by(says: Sender<Wake>) -> Self {
        Self {
            says: Mutex::new(says),
            asked: Mutex::default(),
            ran: Mutex::default(),
            tries: Tries::default(),
        }
    }

    /// Who is told what the round that begins did.
    pub fn who_waits(&self) -> Vec<Sender<Vec<Stood>>> {
        std::mem::take(&mut *lock(&self.asked))
    }
}

/// Between two rounds a plugin asks for. By itself one goes soon after anything changes.
const APART: Duration = Duration::from_secs(2);
const LONGEST_WAIT: Duration = Duration::from_secs(60);

/// A round now, and what it did. It is that of every mirror, for one may take the file another goes to.
pub fn now(
    app: &tauri::AppHandle,
    plugin: &str,
    stopped: &dyn Fn() -> bool,
) -> Result<Vec<Stood>, Refused> {
    let one = app.try_state::<Mirroring>().ok_or(Refused::Failed)?;
    let since = Instant::now();
    if !apart(&mut lock(&one.ran), plugin, since) {
        return Err(Refused::Full);
    }
    let (tells, told) = mpsc::channel();
    lock(&one.asked).push(tells);
    wake(app, Wake::Now);
    waited(&told, since + LONGEST_WAIT, stopped)
}

/// Whether it is time for another one of this plugin.
fn apart(ran: &mut BTreeMap<String, Instant>, plugin: &str, now: Instant) -> bool {
    ran.retain(|_, last| now.duration_since(*last) < APART);
    let due = !ran.contains_key(plugin);
    if due {
        ran.insert(plugin.to_owned(), now);
    }
    due
}

fn waited(
    told: &Receiver<Vec<Stood>>,
    until: Instant,
    stopped: &dyn Fn() -> bool,
) -> Result<Vec<Stood>, Refused> {
    loop {
        match told.recv_timeout(Duration::from_millis(100)) {
            Ok(stood) => return Ok(stood),
            Err(RecvTimeoutError::Disconnected) => return Err(Refused::Busy),
            Err(RecvTimeoutError::Timeout) if stopped() => return Err(Refused::Cancelled),
            Err(RecvTimeoutError::Timeout) if Instant::now() >= until => return Err(Refused::Busy),
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

/// What came of telling the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    /// They were told, or want no notices.
    Done,
    /// It waits for another time, which is this far when anybody knows.
    Later(Option<Duration>),
}

fn lock<T>(one: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    one.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether what that plugin asks of its mirrors has to wait until they take over from the old round.
pub fn goes_over_first(app: &tauri::AppHandle, plugin: &dyn Mirrored) -> bool {
    let one = app.try_state::<Mirroring>();
    let Some((one, machine)) = one.zip(tisty_core::machine::here()) else {
        return false;
    };
    // With no home to write in, the old round never goes, and there is none to wait for.
    if Homes::here().is_none() {
        return false;
    }
    let paths = held(&app.state::<Mutex<Session>>()).paths.clone();
    busy(&one.tries, (paths.data(), &machine), plugin)
}

/// Said by whoever changes something. It costs nothing where no mirror is kept.
pub fn wake(app: &tauri::AppHandle, wake: Wake) {
    if let Some(one) = app.try_state::<Mirroring>() {
        let says = one.says.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = says.send(wake);
    }
}

/// Said by whoever changes the book of the mirrors, a plugin or the person: who shows it reads it again, and what it
/// now lets go goes.
pub fn noted(app: &tauri::AppHandle) {
    let _ = ToWindow::PluginMirrors.everywhere(app);
    wake(app, Wake::Stirred);
}

/// A plugin changed what it keeps for itself, which only it knows when it stays on this computer.
pub fn owned(app: &tauri::AppHandle, record: &Installed) {
    let by = crate::plugins::kept::synced::whose(record);
    let state = held(&app.state::<Mutex<Session>>()).state.clone();
    let takes = |union: Union| !union.own.is_empty();
    let mut its = state.mirrors().filter(|one| *one.whose == by);
    if its.any(|one| one.union.is_some_and(takes)) {
        wake(app, Wake::Look);
    }
}

#[cfg(test)]
#[path = "waking_test.rs"]
mod tests;
