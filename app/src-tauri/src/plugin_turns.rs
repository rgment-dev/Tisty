use std::collections::HashMap;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

struct Turn<T> {
    plugin: String,
    told: Sender<T>,
}

/// What was handed to the page of a plugin and waits for its answer, each by a ticket that serves once.
pub struct Turns<T>(Mutex<HashMap<String, Turn<T>>>);

/// Why nothing was answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unanswered {
    /// It could not be handed over.
    Away,
    Late,
}

impl<T> Default for Turns<T> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<T> Turns<T> {
    fn now(&self) -> MutexGuard<'_, HashMap<String, Turn<T>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Hands it over and waits, with nothing locked meanwhile.
    pub fn wait(
        &self,
        plugin: &str,
        within: Duration,
        hand: impl FnOnce(String) -> bool,
    ) -> Result<T, Unanswered> {
        let ticket = ulid::Ulid::generate().to_string();
        let (told, answer) = channel();
        let turn = Turn {
            plugin: plugin.to_owned(),
            told,
        };
        self.now().insert(ticket.clone(), turn);
        let said = match hand(ticket.clone()) {
            true => answer.recv_timeout(within).map_err(|why| match why {
                RecvTimeoutError::Timeout => Unanswered::Late,
                RecvTimeoutError::Disconnected => Unanswered::Away,
            }),
            false => Err(Unanswered::Away),
        };
        self.now().remove(&ticket);
        said
    }

    /// Said for another plugin than the one it was handed to, when whose it is is known, it goes on waiting.
    pub fn answered(&self, by: Option<&str>, ticket: &str, said: T) {
        let turn = {
            let mut now = self.now();
            let its = |one: &Turn<T>| by.is_none_or(|by| by == one.plugin);
            now.get(ticket).is_some_and(its).then(|| now.remove(ticket))
        };
        if let Some(turn) = turn.flatten() {
            let _ = turn.told.send(said);
        }
    }

    #[cfg(test)]
    pub fn none(&self) -> bool {
        self.now().is_empty()
    }
}
