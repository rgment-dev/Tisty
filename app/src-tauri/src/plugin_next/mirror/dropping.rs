//! A mirror a plugin keeps no more. Both sides stay as they are, and nothing is written nor taken away.

use std::sync::Mutex;

use jiff::Timestamp;
use tisty_core::api::syncing::mirror::{Book, DRAWER, named as mirror_of};
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;

use super::list::Looked;
use crate::plugins::kept::synced::whose;
use crate::{Session, held};

pub fn drop(session: &Mutex<Session>, record: &Installed, key: &str) -> Result<(), Fault> {
    let looked = Looked::of(session);
    let by = whose(record);
    let (was, out) = {
        let mut now = held(session);
        let mut mine = now.state.mirrors().filter(|one| *one.whose == by);
        let was = mine
            .find(|one| one.key == key)
            .map(|one| one.union)
            .ok_or(Refused::Missing)?;
        std::mem::drop(mine);
        let (at, device) = (Timestamp::now(), now.config.device_id.clone());
        let gone = vec![(key.to_owned(), None)];
        let ops = now.state.mirroring(&device, at, &by, gone);
        let mut ops = ops.map_err(|why| super::asked::unset(&why))?;
        let out = (now.state).releasing_none(&device, at, &by, &mirror_of(&by, key));
        ops.extend(out.map_err(|_| Refused::Failed)?);
        crate::plugins::kept::stored::keep(&mut now, record, DRAWER, at, ops)?;
        (was, now.state.released())
    };
    // Its own pauses go with it, and what the person loosened. What they paused or tightened stays, or to set it again by
    // the same name would let it go on.
    let machine = looked.machine().ok_or(Refused::Failed)?;
    let name = mirror_of(&by, key);
    let _ = Book::take_back(&looked.home(), machine, |book| {
        book.unpause_aside(&name);
        book.releases(out);
        book.tighten(&name, was.as_ref());
    });
    Ok(())
}

#[cfg(test)]
#[path = "dropping_test.rs"]
mod tests;
