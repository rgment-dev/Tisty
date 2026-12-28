use std::sync::{Arc, Mutex, MutexGuard};

use tisty_core::event::DeviceId;
use tisty_core::{Paths, State};

use super::{Session, projected};
use crate::held;

/// What reading a document or an agent's file asks of the session, so it may be read from a photo of it too.
pub trait Reads {
    fn state(&self) -> &State;
    fn paths(&self) -> &Paths;
    fn device(&self) -> &DeviceId;
    fn community(&self) -> bool;
}

impl Reads for Session {
    fn state(&self) -> &State {
        &self.state
    }

    fn paths(&self) -> &Paths {
        &self.paths
    }

    fn device(&self) -> &DeviceId {
        self.store.device()
    }

    fn community(&self) -> bool {
        self.config.community_plugins()
    }
}

impl Reads for MutexGuard<'_, Session> {
    fn state(&self) -> &State {
        &self.state
    }

    fn paths(&self) -> &Paths {
        &self.paths
    }

    fn device(&self) -> &DeviceId {
        self.store.device()
    }

    fn community(&self) -> bool {
        self.config.community_plugins()
    }
}

/// The session as it stood: the disk is read from this one, with the session let go for whoever waits for it.
pub struct Aside {
    state: Arc<State>,
    paths: Paths,
    device: DeviceId,
    community: bool,
}

impl Aside {
    pub fn of(session: &Session) -> Self {
        Self {
            state: session.state.clone(),
            paths: session.paths.clone(),
            device: session.store.device().clone(),
            community: session.config.community_plugins(),
        }
    }

    pub(crate) fn photo(&self) -> &Arc<State> {
        &self.state
    }
}

impl Reads for Aside {
    fn state(&self) -> &State {
        &self.state
    }

    fn paths(&self) -> &Paths {
        &self.paths
    }

    fn device(&self) -> &DeviceId {
        &self.device
    }

    fn community(&self) -> bool {
        self.community
    }
}

/// Reads what other hands wrote with the lock let go: a whole history takes seconds.
pub fn caught_up(session: &Mutex<Session>) -> tisty_core::Result<()> {
    let (stale, paths, moves) = {
        let session = held(session);
        (session.stale(), session.paths.clone(), session.moves())
    };
    if stale {
        let fresh = projected(&paths, moves)?;
        let mut session = held(session);
        // What this window saved during that reading is not in it, though the session already held it.
        if !session.adopt(fresh) && session.stale() {
            session.reproject()?;
        }
    }
    Ok(())
}

/// What the person chose. One that seems made already is weighed again on what the history keeps now, when this copy
/// was left behind: the reading goes with the lock let go, and only then, so one that writes or is refused waits for nothing.
pub fn chosen<T>(
    session: &Mutex<Session>,
    choose: impl Fn(&mut Session) -> crate::Answer<T>,
) -> crate::Answer<T> {
    {
        let mut now = held(session);
        let began = now.writes();
        let said = choose(&mut now);
        if said.is_err() || now.writes() != began || !now.stale() {
            return said;
        }
    }
    caught_up(session)?;
    choose(&mut held(session))
}

/// Where a test looks in just before the agents' documents are read.
#[cfg(not(test))]
#[inline(always)]
pub(crate) fn reads_the_disk() {}

#[cfg(test)]
thread_local! {
    static LOOKS_IN: std::cell::RefCell<Option<Box<dyn Fn()>>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn reads_the_disk() {
    LOOKS_IN.with_borrow(|look| {
        if let Some(look) = look {
            look();
        }
    });
}

#[cfg(test)]
pub(crate) fn looks_in(look: impl Fn() + 'static) {
    LOOKS_IN.set(Some(Box::new(look)));
}

#[cfg(test)]
#[path = "aside_test.rs"]
mod tests;
