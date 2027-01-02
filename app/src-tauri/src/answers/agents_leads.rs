//! The lines through which Gemini reads the files of rules that Tisty writes: what the person sees of them, and when each
//! one goes.

use std::io::ErrorKind;
use std::path::Path;
use std::sync::Mutex;

use tisty_core::api::syncing::agents::{self, Ledger};

use super::agents_ledger;
use super::agents_sync::{gated, here, homes, refused, unlead};
use crate::wiring::agents::{self as places, Homes, Lead, Placed};
use crate::{Answer, Session, held};

/// One of them as it stands in its file now.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Led {
    line: String,
    at: String,
    /// What it names is no longer there, so it loads nothing.
    gone: bool,
}

struct Seen {
    rules: agents::Target,
    lead: Lead,
}

impl Seen {
    fn stands(&self) -> bool {
        let was = agents::seen(&self.lead.target).ok().flatten();
        was.is_some_and(|was| agents::with_line(&was, &self.lead.line) == Ok(None))
    }

    fn is_gone(&self) -> bool {
        let found = std::fs::symlink_metadata(&self.rules.at);
        found.is_err_and(|why| why.kind() == ErrorKind::NotFound)
    }
}

/// Only the lines Tisty put, whether or not they are still there.
fn put(session: &Session, homes: &Homes, ledger: &Ledger) -> Vec<Seen> {
    let Some((root, memory)) = places::gemini_memory(homes) else {
        return Vec::new();
    };
    let gate = gated(session, ledger);
    let named = ledger.leads(&memory).filter_map(places::led_file);
    let rules = named.map(|file| gate.target(ledger, root.clone(), root.join(file), "gemini"));
    rules
        .filter_map(|rules| {
            let lead = places::lead_of(&rules)?;
            Some(Seen { rules, lead })
        })
        .collect()
}

fn told(session: &Session, homes: &Homes, here: &str) -> Vec<Led> {
    let ledger = agents_ledger::open(&session.paths, here);
    let all = put(session, homes, &ledger);
    all.iter()
        .filter(|one| one.stands())
        .map(|one| Led {
            line: one.lead.line.clone(),
            at: one.lead.target.at.to_string_lossy().into_owned(),
            gone: one.is_gone(),
        })
        .collect()
}

/// It stays noted as put by Tisty, and so the one who took it out is the person: no round puts it back.
fn taken_out(session: &Session, homes: &Homes, here: &str, line: &str) -> Answer<Vec<Led>> {
    let mut ledger = agents_ledger::open(&session.paths, here);
    let all = put(session, homes, &ledger);
    if let Some(one) = all.iter().find(|one| one.lead.line == line) {
        let (data, target) = (session.paths.data(), &one.lead.target);
        agents::lead_withdrawn(data, &mut ledger, target, line).map_err(refused)?;
    }
    Ok(told(session, homes, here))
}

/// A rule that its mirror took away leaves no line behind, as when the old round took it. One still meant to be there
/// keeps its line.
pub(crate) fn followed(session: &Session, homes: &Homes, ledger: &mut Ledger) {
    let data: &Path = session.paths.data();
    let all = put(session, homes, ledger);
    let gone: Vec<&Seen> = (all.iter())
        .filter(|one| one.is_gone() && one.stands())
        .collect();
    if gone.is_empty() {
        return;
    }
    let placed = places::targets(homes, &gated(session, ledger), ledger);
    let goes = |one: &Placed, rules: &Path| agents::same_file(&one.target.at, rules);
    for one in gone {
        if !placed.iter().any(|placed| goes(placed, &one.rules.at)) {
            unlead(data, ledger, &one.rules);
        }
    }
}

#[tauri::command(async)]
pub fn agents_leads(session: tauri::State<'_, Mutex<Session>>) -> Answer<Vec<Led>> {
    let homes = homes()?;
    Ok(told(&held(&session), &homes, &here()))
}

#[tauri::command(async)]
pub fn agents_lead_out(
    session: tauri::State<'_, Mutex<Session>>,
    line: String,
) -> Answer<Vec<Led>> {
    let homes = homes()?;
    taken_out(&held(&session), &homes, &here(), &line)
}

#[cfg(test)]
#[path = "agents_leads_test.rs"]
mod tests;
