//! A mirror a plugin keeps no more. Both sides stay as they are, and nothing is written nor taken away.

use std::sync::Mutex;

use jiff::Timestamp;
use tisty_core::api::syncing::mirror::{Book, DRAWER, named as mirror_of};
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;

use super::list::Looked;
use crate::plugin_synced::whose;
use crate::{Session, held};

// Until mirror.drop asks the person, nobody calls it.
#[cfg_attr(not(test), expect(dead_code))]
pub fn drop(session: &Mutex<Session>, record: &Installed, key: &str) -> Result<(), Fault> {
    let looked = Looked::of(session);
    let by = whose(record);
    {
        let mut now = held(session);
        let known = (now.state.mirrors()).any(|one| *one.whose == by && one.key == key);
        if !known {
            return Err(Refused::Missing.into());
        }
        let (at, device) = (Timestamp::now(), now.config.device_id.clone());
        let gone = vec![(key.to_owned(), None)];
        let ops = now.state.mirroring(&device, at, &by, gone);
        let ops = ops.map_err(|why| super::asked::unset(&why))?;
        super::super::store::keep(&mut now, record, DRAWER, at, ops)?;
    }
    // Its own pauses go with it. What the person paused stays, or to set it again by the same name would let it go on.
    let machine = looked.machine().ok_or(Refused::Failed)?;
    let name = mirror_of(&by, key);
    let _ = Book::take_back(&looked.home(), machine, |book| book.unpause_aside(&name));
    Ok(())
}

#[cfg(test)]
#[path = "dropping_test.rs"]
mod tests;
