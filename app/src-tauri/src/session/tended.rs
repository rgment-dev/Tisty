use std::collections::HashMap;

use tisty_core::model::TaskId;
use tisty_core::{Event, Op, Pen};

use super::Session;
use crate::plugins::kept::pace::Pace;

type At = Option<jiff::Timestamp>;

/// What is remembered of the tasks plugins change, while Tisty is open.
#[derive(Default)]
pub struct Tended {
    pub pace: Pace,
    /// When a task was closed before a plugin opened it, and when taking that back closed it again.
    pub closed_again: HashMap<TaskId, (At, At)>,
}

impl Session {
    /// As `commit_all`, unless `settled` says so of the whole store with nobody else writing. False when it did.
    pub fn commit_unless(
        &mut self,
        ops: Vec<Op>,
        settled: impl FnOnce(&[Event]) -> bool,
    ) -> tisty_core::Result<bool> {
        let mut wrote = false;
        self.committed(ops, |store, ops| {
            let written = store.write_unless(ops, settled)?;
            wrote = written.is_some();
            Ok(written.unwrap_or_default())
        })?;
        Ok(wrote)
    }
}
