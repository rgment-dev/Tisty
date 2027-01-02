//! The old round of Agents and what waits until the mirrors take over from it.

use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};

use tisty_core::api::syncing::agents::{self, Ledger};

use super::Mirrored;
use crate::wiring::agents::whose;

/// How many times in a row it is tried before the person is told. It is tried again after that too, only not so soon.
pub const TRIES: u8 = 3;

/// What is counted from one look to the next.
#[derive(Default)]
pub struct Tries {
    /// How many times in a row it could not go.
    pub failed: AtomicU8,
    /// How many looks in a row found the old book damaged. One that is locked or away is no such look.
    pub damaged: AtomicU8,
}

/// What the old book of this computer says about it.
pub enum Led {
    /// The old round never wrote here, so there is nothing to wait for.
    Nothing,
    /// One is kept and nobody can tell what it says now.
    Unread,
    /// The same, and no wait mends it.
    Damaged,
    Before(Ledger),
    Over(Ledger),
}

impl Led {
    #[allow(clippy::disallowed_methods)]
    pub fn of(data: &Path, machine: &str) -> Self {
        match Ledger::whole(data, machine) {
            Some(one) if !one.consented() => Self::Nothing,
            Some(one) if agents::not_yet(&one) => Self::Before(one),
            Some(one) => Self::Over(one),
            None if !Ledger::is_kept(data) => Self::Nothing,
            None if Ledger::is_damaged(data) => Self::Damaged,
            None if Ledger::mine(data, machine).is_none() => Self::Nothing,
            None => Self::Unread,
        }
    }
}

/// Whether what it asks of its mirrors has to wait, as the old round is still the one that writes. Once it was told that
/// it cannot go over, nothing is waited for.
pub fn busy(tries: &Tries, (data, machine): (&Path, &str), plugin: &dyn Mirrored) -> bool {
    (plugin.speaks_next() && plugin.whose() == whose())
        && ["mirror.out", "mirror.obeyed"]
            .iter()
            .all(|one| plugin.holds(one))
        && tries.failed.load(Ordering::Relaxed) < TRIES
        && !matches!(Led::of(data, machine), Led::Nothing | Led::Over(_))
}
