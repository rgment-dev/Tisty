use std::path::Path;
use std::sync::Mutex;

use tisty_core::api::syncing::agents;

use super::agents_chosen::{made_again, taken_away};
use super::agents_ledger;
use super::agents_switched::told;
use super::agents_sync::{Rounded, asked_to_write, gated, here, homes, joined_here, round_now};
use crate::wiring::agents::{self as places, Homes};
use crate::{Answer, Session, held};

#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Restored {
    pub wrote: usize,
    pub failed: usize,
    pub round: Rounded,
}

pub(crate) fn restored_here(session: &Session, homes: &Homes, here: &str) -> Answer<Restored> {
    let data = session.paths.data();
    let mut ledger = agents_ledger::open(&session.paths, here);
    let placed = places::targets(homes, &gated(session, &ledger), &ledger);
    let mut out = Restored::default();
    let gone = taken_away(&session.paths.mirrors(), &ledger, &placed);
    let (theirs, gone): (Vec<_>, Vec<_>) =
        (gone.into_iter()).partition(|target| agents::the_mirrors(&ledger, target));
    let at: Vec<&Path> = theirs.iter().map(|target| target.at.as_path()).collect();
    // Mirrors that cannot be told stop nothing of what Tisty writes by itself.
    out.wrote = made_again(session, &at).map_or_else(|why| unwritten(&why.code), |back| back.len());
    out.failed = at.len() - out.wrote;
    for target in gone {
        match agents::restored(data, &mut ledger, target) {
            Ok(()) => out.wrote += 1,
            Err(why) => {
                out.failed += 1;
                unwritten(&why);
            }
        }
    }
    if out.wrote > 0 {
        let _ = ledger.keep(data);
    }
    out.round = round_now(session, homes, &mut ledger);
    Ok(out)
}

fn unwritten(why: &impl ToString) -> usize {
    tisty_core::witness::warn(
        tisty_core::witness::channel::AGENT,
        "a file taken away from an agent could not be written again",
        &[("why", tisty_core::witness::Fact::Why(why.to_string()))],
    );
    0
}

/// «Write them again»: only files taken away whole come back, never one the person changed.
#[tauri::command(async)]
pub fn agents_restore(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<Restored> {
    let homes = homes()?;
    let done = {
        let mut session = held(&session);
        asked_to_write(&session)?;
        joined_here(&mut session)?;
        restored_here(&session, &homes, &here())?
    };
    told(&app);
    Ok(done)
}

#[cfg(test)]
#[path = "agents_vanished_test.rs"]
mod tests;
