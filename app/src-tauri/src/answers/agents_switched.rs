//! The switches of Agents. Once it went over, its mirrors are what writes, so each switch is a pause there too.

use tisty_core::api::syncing::agents::{self, Ledger, Room};
use tisty_core::api::syncing::mirror::{Book, Pause};

use super::agents_sync::refused;
use crate::wiring::agents::{self as places, Homes};
use crate::{Answer, Refusal, Session};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Switched {
    Done,
    /// Turned back on, and the person paused the same or more of it apart: that stays as they said.
    Held,
}

/// Keeps what a switch said, in the order that never leaves the book of Agents saying off while its mirrors go on. With
/// that book unread nobody knows whether it went over, so what is turned off is told to the mirrors alone.
pub(crate) fn kept(
    session: &Session,
    homes: &Homes,
    ledger: &Ledger,
    assistant: Option<&str>,
    on: bool,
) -> Answer<Switched> {
    let keep = || ledger.keep(session.paths.data()).map_err(refused);
    if on {
        keep()?;
    }
    let told = match ledger.went_over() || ledger.is_spared() {
        true => in_the_mirrors(session, homes, assistant, on)?,
        false => Switched::Done,
    };
    if !on && !ledger.is_spared() {
        keep()?;
    }
    Ok(told)
}

fn in_the_mirrors(
    session: &Session,
    homes: &Homes,
    assistant: Option<&str>,
    on: bool,
) -> Answer<Switched> {
    let unreadable = || Refusal::of("unreadable");
    let machine = tisty_core::machine::here().ok_or_else(unreadable)?;
    let all = stopped_by(homes, assistant);
    Book::change(&session.paths.mirrors(), &machine, |book| {
        for one in &all {
            book.pause_aside(one.clone(), !on);
        }
        match on && all.iter().any(|one| book.paused_by_person(one)) {
            true => Switched::Held,
            false => Switched::Done,
        }
    })
    .map_err(|_| unreadable())
}

/// What a switch let go on goes now, and whoever shows the mirrors reads them again.
pub(crate) fn told(app: &tauri::AppHandle) {
    #[cfg(tisty_flag = "plugin_api_next")]
    {
        use tisty_plugin::watching::MIRROR;
        let agents = places::whose().plugin;
        crate::plugin_next::live::moved(app, MIRROR, Some(&agents));
        crate::plugin_mirroring::noted(app);
    }
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    let _ = app;
}

fn stopped_by(homes: &Homes, assistant: Option<&str>) -> Vec<Pause> {
    let rooms = places::rooms(homes);
    let rooms: Vec<Room<'_>> = rooms.iter().map(places::as_room).collect();
    let all = agents::switch(&rooms, &places::whose(), assistant);
    all.into_iter().collect()
}

#[cfg(test)]
#[path = "agents_switched_test.rs"]
mod tests;
