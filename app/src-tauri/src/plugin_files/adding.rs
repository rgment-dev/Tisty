//! What a plugin brings into Tisty. It is kept beside whatever the person has, never told that they had it, and the
//! person may take it back while nothing uses it.

use std::collections::{HashMap, VecDeque};
use std::io::ErrorKind;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use tisty_core::Error;
use tisty_core::api::documents::attach::{self, Brought, Retired, Via};
use tisty_core::api::sharing::veiled::Hides;
use tisty_plugin::calls::files::{
    BYTES_ADDED_A_DAY, FileAdded, FilesAdd, LARGEST_ADDED, MOST_ADDED_A_DAY,
};
use tisty_plugin::calls::things::{Outcome, Thing};
use tisty_plugin::calls::{Fault, Refused};

use super::attached::Kept;
use super::{in_a_place, kept_in, place_of, said, taken};
use crate::answers::attaching::Keeping;
use crate::plugin_next::Asked;
use crate::plugin_undo::{Did, Done, offer};
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::synced::whose;
use crate::plugins::kept::why::failed;
use crate::{Answer, Session, held};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// What each plugin brought in the last day, so none fills the disk while nobody looks.
#[derive(Default)]
pub struct Added(Mutex<HashMap<String, VecDeque<(Instant, u64)>>>);

impl Added {
    fn fits(&self, plugin: &str, bytes: u64, now: Instant) -> Result<(), Refused> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let day = all.entry(plugin.to_owned()).or_default();
        day.retain(|(at, _)| now.saturating_duration_since(*at) < DAY);
        let held: u64 = day.iter().map(|(_, bytes)| bytes).sum();
        if day.len() >= MOST_ADDED_A_DAY || held.saturating_add(bytes) > BYTES_ADDED_A_DAY {
            return Err(Refused::Full);
        }
        day.push_back((now, bytes));
        Ok(())
    }

    /// What was asked for and wrote nothing.
    fn give_back(&self, plugin: &str, bytes: u64, now: Instant) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(day) = all.get_mut(plugin)
            && let Some(at) = day.iter().rposition(|one| *one == (now, bytes))
        {
            day.remove(at);
        }
    }
}

pub fn add(asked: &Asked<'_>) -> Result<Value, Fault> {
    use tauri::Manager;
    let FilesAdd { name, from, bytes } = tisty_plugin::calls::read(asked.args)?;
    let name = name.as_str();
    let bytes = match (from.0, bytes.0) {
        (Some(Thing::Text { text }), None) => text.as_str().as_bytes().to_vec(),
        (Some(of @ Thing::Place { .. }), None) => of_a_place(asked, &of, name)?,
        (Some(_), None) => return Err(Refused::Unfit.into()),
        (None, Some(bytes)) => STANDARD
            .decode(bytes.as_str())
            .map_err(|_| Fault::invalid("bytes"))?,
        _ => return Err(Fault::invalid("from")),
    };
    let session = asked.app.state::<Mutex<Session>>();
    caught_up(&session)?;
    let bytes_long = bytes.len() as u64;
    let day = asked.app.state::<Added>();
    let began = Instant::now();
    day.fits(&asked.record.id, bytes_long, began)?;

    let brought = {
        let turn = asked.app.state::<Keeping>().turn();
        let _alone = turn.lock().unwrap_or_else(PoisonError::into_inner);
        match (asked.stopped)() {
            true => Err(Refused::Cancelled.into()),
            false => kept(&kept_in(asked, &session), name, &bytes),
        }
    };
    if !brought.as_ref().is_ok_and(|one| one.new) {
        day.give_back(&asked.record.id, bytes_long, began);
    }
    let brought = brought?;
    if brought.new {
        let done = vec![Done::new(Did::FileKept, name)];
        let at = brought.kept.at.clone();
        offer(asked.app, asked.record, done, move |app| {
            undone(&app.state::<Mutex<Session>>(), &at)
        });
    }
    let of = json!({ "attached": brought.kept.at });
    Ok(said(&FileAdded {
        answer: Outcome::Done,
        things: vec![serde_json::from_value(of).map_err(|_| Refused::Failed)?],
        cite: Some(brought.kept.written(name)),
    })?)
}

/// Under the ending it has there: named as another thing, less of what it says would be covered when it is read here.
fn of_a_place(asked: &Asked<'_>, of: &Thing, name: &str) -> Result<Vec<u8>, Fault> {
    let (named, inside) = place_of(of)?;
    let (at, bytes) = in_a_place(asked, named, |here, place, unasked| {
        taken(here, place, inside, LARGEST_ADDED, unasked)
    })?;
    may_be_brought(&at, name)?;
    Ok(bytes)
}

fn may_be_brought(at: &Path, name: &str) -> Result<(), Fault> {
    let there = at.file_name().unwrap_or_default().to_string_lossy();
    if Hides::of(&there) == Hides::Every {
        return Err(Refused::Unfit.into());
    }
    let ending = |of: &Path| of.extension().map(|one| one.to_ascii_lowercase());
    match ending(at) == ending(Path::new(name)) {
        true => Ok(()),
        false => Err(Fault::invalid("name")),
    }
}

fn kept(seen: &Kept<'_>, name: &str, bytes: &[u8]) -> Result<Brought, Fault> {
    bring_in(seen, name, bytes).map_err(unkept)
}

/// Keeps what a plugin brings and writes down whose it is. One not written down is set aside, so trying again
/// leaves no second copy of it.
pub(super) fn bring_in(seen: &Kept<'_>, name: &str, bytes: &[u8]) -> tisty_core::Result<Brought> {
    let (state, root) = {
        let now = held(seen.session);
        (now.state.clone(), now.paths.data().to_path_buf())
    };
    let lent = seen.lent();
    let brought = attach::bring(bytes, name, &root, &state, &lent)?;
    let told = brought.kept.told(match whose(seen.record).loose {
        true => Via::LoosePlugin,
        false => Via::Plugin,
    });
    let plugin = seen.record.id.as_str();
    let wrote = match brought.new {
        true => held(seen.session).as_plugin(plugin, |now| now.commit(told)),
        false => Ok(()),
    };
    wrote.map_err(|why| {
        // Any other may come with it written already, and what the log keeps is not taken from under it.
        if matches!(why, Error::AlreadyRunning) {
            let now = jiff::Timestamp::now().as_second();
            let _ = attach::set_aside(&root, &brought.kept.at, now);
        }
        why
    })?;
    Ok(brought)
}

fn unkept(why: Error) -> Fault {
    match why {
        Error::Io(why) if why.kind() == ErrorKind::StorageFull => Refused::Full.into(),
        why => failed(why),
    }
}

/// Only while nothing uses it: what the person made of it is never thrown out.
fn undone(session: &Mutex<Session>, at: &str) -> Answer<()> {
    let mut now = held(session);
    now.reload()?;
    now.retire(&[at.to_owned()], Retired::Unused).map(|_| ())
}

#[cfg(test)]
#[path = "adding_test.rs"]
mod tests;
