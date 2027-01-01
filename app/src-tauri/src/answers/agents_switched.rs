//! The switches of Agents. Once it went over, its mirrors are what writes, so each switch is a pause there too.

use std::collections::BTreeMap;

use tisty_core::api::syncing::agents::{Ledger, Room, Switches, Went};
use tisty_core::api::syncing::mirror::Book;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::api::syncing::mirror::{Pause, named};

use super::agents_rest::going_to;
use super::agents_sync::{gated, refused};
use crate::session::{Aside, Reads};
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
        true => in_the_mirrors(session, homes, ledger, assistant, on)?,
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
    ledger: &Ledger,
    assistant: Option<&str>,
    on: bool,
) -> Answer<Switched> {
    let unreadable = || Refusal::of("unreadable");
    let machine = tisty_core::machine::here().ok_or_else(unreadable)?;
    switches(session, homes, ledger, |by| {
        Book::change(&session.paths.mirrors(), &machine, |book| {
            let all = by.stops(assistant, book);
            for one in &all {
                book.pause_aside(one.clone(), !on);
            }
            match on && all.iter().any(|one| book.paused_by_person(one)) {
                true => Switched::Held,
                false => Switched::Done,
            }
        })
    })
    .map_err(|_| unreadable())
}

/// What a switch let go on goes now, and whoever shows the mirrors reads them again.
pub(crate) fn told(app: &tauri::AppHandle) {
    #[cfg(tisty_flag = "plugin_api_next")]
    {
        use tisty_plugin::watching::MIRROR;
        let agents = places::whose().plugin;
        crate::plugins::kept::watches::moved(app, MIRROR, Some(&agents));
        crate::plugin_mirroring::noted(app);
    }
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    let _ = app;
}

fn switches<T>(
    session: &impl Reads,
    homes: &Homes,
    ledger: &Ledger,
    how: impl FnOnce(&Switches<'_>) -> T,
) -> T {
    let rooms = places::rooms(homes);
    let rooms: Vec<Room<'_>> = rooms.iter().map(places::as_room).collect();
    let here = tisty_core::machine::here().unwrap_or_default();
    how(&Switches {
        whose: &places::whose(),
        state: session.state(),
        rooms: &rooms,
        targets: &going_to(homes, &gated(session, ledger), ledger),
        went: &Went::open(session.paths().data(), &here).unwrap_or_default(),
    })
}

/// The assistants with something the person paused by hand in the mirrors, which a yes to syncing leaves as it is.
pub(crate) fn paused_by_them(
    session: &Session,
    homes: &Homes,
    ledger: &Ledger,
) -> Vec<&'static str> {
    let here = tisty_core::machine::here().unwrap_or_default();
    let book = Book::open(&session.paths.mirrors(), &here).ok();
    let Some(book) = book.filter(|_| ledger.went_over() && ledger.syncs("")) else {
        return Vec::new();
    };
    let each = places::rooms(homes).iter().map(|one| one.2).collect();
    switches(session, homes, ledger, |by| by.paused_by_hand(&each, &book))
}

/// In how many mirrors each switch that is off still has something paused, once the person let the rest go on. The one of
/// all of them goes by no name.
pub(crate) fn left(
    session: &impl Reads,
    homes: &Homes,
    ledger: &Ledger,
) -> BTreeMap<&'static str, usize> {
    let each = places::rooms(homes).into_iter().map(|one| one.2);
    let off: Vec<&str> = (each.chain([""]))
        .filter(|one| !ledger.syncs(one))
        .collect();
    let here = tisty_core::machine::here().unwrap_or_default();
    let book = Book::open(&session.paths().mirrors(), &here).ok();
    let Some(book) = book.filter(|_| ledger.went_over() && !off.is_empty()) else {
        return BTreeMap::new();
    };
    switches(session, homes, ledger, |by| {
        let left = |one: &str| by.left((!one.is_empty()).then_some(one), &book);
        let all = off.into_iter().map(|one| (one, left(one)));
        all.filter(|(_, left)| *left > 0).collect()
    })
}

#[tauri::command(async)]
pub fn agents_left_paused(
    session: tauri::State<'_, std::sync::Mutex<Session>>,
) -> Answer<BTreeMap<&'static str, usize>> {
    let homes = super::agents_sync::homes()?;
    let seen = Aside::of(&crate::held(&session));
    let ledger = super::agents_ledger::open(seen.paths(), &super::agents_sync::here());
    Ok(left(&seen, &homes, &ledger))
}

/// What is let go on in the mirrors themselves: one of them or all, in one place or in all.
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) struct LetGo<'a> {
    pub mirror: Option<&'a str>,
    pub place: Option<&'a str>,
}

#[cfg(tisty_flag = "plugin_api_next")]
impl LetGo<'_> {
    fn reaches(&self, one: &Pause) -> bool {
        let named = |key| named(&places::whose(), key) == one.mirror;
        let there = |at| one.place.as_deref().is_none_or(|place| place == at);
        self.mirror.is_none_or(named) && self.place.is_none_or(there)
    }
}

/// The person let that go on in the mirrors: each switch left with nothing stopped goes back on, and every window looks
/// again at what is left.
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn resumed(
    app: &tauri::AppHandle,
    session: &std::sync::Mutex<Session>,
    plugin: &str,
    what: &LetGo<'_>,
) -> Answer<()> {
    if plugin != places::whose().plugin {
        return Ok(());
    }
    let homes = super::agents_sync::homes()?;
    let here = super::agents_sync::here();
    resumed_in(&crate::held(session), &homes, &here, what)?;
    let _ = crate::to_window::ToWindow::AgentsTurned.everywhere(app);
    Ok(())
}

#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn resumed_in(
    session: &Session,
    homes: &Homes,
    here: &str,
    what: &LetGo<'_>,
) -> Answer<()> {
    let unwritable = || Refusal::of("unwritable");
    let mut ledger = super::agents_ledger::open(&session.paths, here);
    if !ledger.went_over() || ledger.is_spared() {
        return Ok(());
    }
    let machine = tisty_core::machine::here().ok_or_else(unwritable)?;
    let was = ledger.clone();
    switches(session, homes, &was, |by| {
        Book::change(&session.paths.mirrors(), &machine, |book| {
            let mut then = book.clone();
            let turned = by.resumed(&mut ledger, &mut then, &|one| what.reaches(one));
            if turned {
                ledger.keep(session.paths.data()).map_err(refused)?;
                *book = then;
            }
            Ok(())
        })
    })
    .map_err(|_| unwritable())?
}

/// Whether a switch the person turned off is what stops any of that, so the plugin may not let it go on by itself.
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn off_by_switch(
    session: &std::sync::Mutex<Session>,
    plugin: &str,
    what: &LetGo<'_>,
) -> Answer<bool> {
    if plugin != places::whose().plugin {
        return Ok(false);
    }
    let homes = super::agents_sync::homes()?;
    let here = super::agents_sync::here();
    off_by_switch_in(&crate::held(session), &homes, &here, what)
}

#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn off_by_switch_in(
    session: &Session,
    homes: &Homes,
    here: &str,
    what: &LetGo<'_>,
) -> Answer<bool> {
    let ledger = super::agents_ledger::open(&session.paths, here);
    if !ledger.went_over() {
        return Ok(false);
    }
    let unreadable = || Refusal::of("unreadable");
    let machine = tisty_core::machine::here().ok_or_else(unreadable)?;
    let book = Book::open(&session.paths.mirrors(), &machine).map_err(|_| unreadable())?;
    Ok(switches(session, homes, &ledger, |by| {
        by.holds(&ledger, &book, &|one| what.reaches(one))
    }))
}

#[cfg(test)]
#[path = "agents_switched_test.rs"]
mod tests;
