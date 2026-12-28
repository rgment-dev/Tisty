use std::path::Path;

use super::Store;
use super::known::{self, Doubt};
use crate::event::{Event, Op};
use crate::model::TaskId;
use crate::witness::{self, Fact, channel};
use crate::{Result, State};

impl Store {
    /// Writes only if `settled` still agrees once the lock is held. Reading the store, deciding,
    /// and then writing lets two callers both decide yes on the same absent thing.
    pub fn append_batch_unless(
        &mut self,
        ops: Vec<Op>,
        settled: impl FnOnce(&[Event]) -> bool,
    ) -> Result<Option<Vec<Event>>> {
        self.append_judged(ops, None, |_| Err(Doubt::Asked), settled)
    }

    /// Writes on a task unless it was erased, which would swallow what is written in silence.
    pub fn append_batch_on(&mut self, ops: Vec<Op>, id: TaskId) -> Result<Option<Vec<Event>>> {
        let read = read_beforehand(&self.root);
        self.append_judged(
            ops,
            read,
            |root| match known::caught_up(root)? {
                known if known.erased(id) => Err(Doubt::Erased),
                known => Ok(known.newest()),
            },
            |events| State::gone_from(events, id),
        )
    }

    /// Writes after everything the store holds, with nothing in it to check.
    pub fn append_batch_last(&mut self, ops: Vec<Op>) -> Result<Vec<Event>> {
        let read = read_beforehand(&self.root);
        self.append_judged(
            ops,
            read,
            |root| known::caught_up(root).map(|known| known.newest()),
            |_| false,
        )
        .map(Option::unwrap_or_default)
    }

    /// Why the last checked write read the whole history; none when what was new was enough.
    pub fn doubted(&self) -> Option<Doubt> {
        self.doubt
    }

    /// `known` gives the latest moment in the store when what this process knows lets the write
    /// through; any doubt asks `settled` with the whole history. `read` is why it was read before.
    fn append_judged(
        &mut self,
        ops: Vec<Op>,
        read: Option<Doubt>,
        known: impl FnOnce(&Path) -> std::result::Result<Option<jiff::Timestamp>, Doubt>,
        settled: impl FnOnce(&[Event]) -> bool,
    ) -> Result<Option<Vec<Event>>> {
        let batch = (ops.len() > 1).then(ulid::Ulid::generate);
        let root = self.root.clone();

        self.locked(|s| {
            crate::cache::seam("held");
            let near = known(&root);
            s.doubt = read.or(near.err());
            let newest = match near {
                Ok(newest) => newest,
                Err(why) => {
                    whole_read(why);
                    let held = known::read_whole(&root)?;
                    if settled(&held) {
                        return Ok(None);
                    }
                    held.iter().map(|one| one.timestamp).max()
                }
            };
            // Judged against the whole log, written after the whole log: a clock behind another
            // machine's would otherwise stamp this before the event that let it through, and
            // the replay — sorted by stamp — would let it go everywhere.
            if let Some(newest) = newest {
                s.after(newest);
            }
            let mut written = Vec::with_capacity(ops.len());
            for op in ops {
                let mut event = s.minted(op);
                event.batch = batch;
                written.push(event);
            }
            s.write_all(&written)?;
            Ok(Some(written))
        })
    }

    pub(crate) fn after(&mut self, newest: jiff::Timestamp) {
        if newest >= self.head {
            self.head = newest
                .checked_add(jiff::SignedDuration::from_micros(1))
                .unwrap_or(newest);
            self.seq = 0;
        }
    }
}

/// Nobody can write while the lock is held, so the long reading is done before asking for it. What
/// fails here is read again under the lock, which is what answers for it.
fn read_beforehand(root: &Path) -> Option<Doubt> {
    let why = known::caught_up(root).err()?;
    whole_read(why);
    let _ = known::read_whole(root);
    Some(why)
}

fn whole_read(why: Doubt) {
    witness::trace(
        channel::STORE,
        "a checked write read the whole history",
        &[("why", Fact::Code(why.code()))],
    );
}
