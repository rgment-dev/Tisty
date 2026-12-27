use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tisty_core::api::mcp::agent::veils_in;
use tisty_core::api::mcp::hook_meter::Signal;
use tisty_core::api::syncing::agents::{self, Hand};

use super::agent_docs::{self, AgentDoc, called};
use super::agent_proposals;
use super::agents_homes;
use super::agents_sync::{self, Line, compared, too_long};
use super::hook_signals;
use super::hooks_foreseen::registering_proposed;
use super::papers::writable;
use crate::plugin_agents::hooks::{Shown as Registers, shown as registers};
use crate::plugin_bridge::proposed::plain_to_see;
use crate::wiring::agents::Homes;
use crate::wiring::places::Place;
use crate::{Answer, Refusal, Session, held};

/// What waits for a yes of the person in a document of the agents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Proposal,
    Unagreed,
    Apart,
}

/// All the person is shown of it, with what holds a secret veiled.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub(crate) kind: Kind,
    file: String,
    title: String,
    /// What names the words that wait.
    pub(crate) print: String,
    /// The words of the document they were read against.
    over: String,
    pub(crate) locked: bool,
    pub(crate) lines: Vec<Line>,
    pub(crate) more: bool,
    /// The lines with nothing covered, only for the window, when any is.
    bare: Option<Vec<Line>>,
    pub(crate) against: Option<&'static str>,
    pub(crate) signals: Vec<Signal>,
    retimed: Option<(String, String)>,
    via: Option<String>,
    at: Option<String>,
    stale: bool,
    unfit: Option<&'static str>,
    hand: Option<Hand>,
    approved: Option<&'static str>,
    /// On a proposal over a hook, what registering it here too would do, or why it cannot be.
    registers: Option<Registers>,
    unregistered: Option<Refusal>,
}

/// The same lines, with a veil over each one that carries a secret, and whether any does.
pub(crate) fn veiled(mut lines: Vec<Line>) -> (Vec<Line>, bool) {
    let without = |other: &str| {
        let side = lines.iter().filter(|one| one.side != other);
        let side: Vec<&str> = side.map(|one| one.text.as_str()).collect();
        veils_in(&side.join("\n"))
    };
    let mut veils = without("file");
    veils.extend(without("tisty"));
    let mut any = false;
    for line in &mut lines {
        if let Some(veil) = veils.get(&line.text) {
            line.text.clone_from(veil);
            any = true;
        }
    }
    (lines, any)
}

/// A whole text with the same veil, one line under another.
pub(crate) fn veiled_text(text: &str) -> String {
    let veils = veils_in(text);
    if veils.is_empty() {
        return text.to_string();
    }
    let lines = text.split('\n').map(|line| {
        let bare = line.strip_suffix('\r').unwrap_or(line);
        veils.get(bare).map_or(line, String::as_str)
    });
    lines.collect::<Vec<_>>().join("\n")
}

struct Read {
    lines: Vec<Line>,
    more: bool,
    bare: Option<Vec<Line>>,
}

// A card that differs is shown whole: what changes in it is part of what the person approves.
fn past_an_equal_card<'a>(was: &'a [u8], now: &'a [u8]) -> (&'a [u8], &'a [u8]) {
    match (agents::card_split(was), agents::card_split(now)) {
        (Some((before, was)), Some((after, now))) if before == after => (was, now),
        _ => (was, now),
    }
}

fn read_apart(was: &[u8], now: &[u8]) -> Read {
    let (was, now) = past_an_equal_card(was, now);
    let (was, now) = (&plain_to_see(was), &plain_to_see(now));
    let bare = compared(was, now);
    let (lines, any) = veiled(bare.clone());
    Read {
        lines,
        more: too_long(was) || too_long(now),
        bare: any.then_some(bare),
    }
}

/// What waits in that document, when it does.
pub(crate) fn change_in(
    session: &Session,
    file: &str,
    doc: &AgentDoc,
    kind: Kind,
) -> Answer<Option<Change>> {
    let body = agents_homes::read(session, file)?;
    let blank = Change {
        kind,
        file: file.to_string(),
        title: called(session, file),
        print: doc.print.clone(),
        over: doc.print.clone(),
        locked: writable(&session.state, file).is_err(),
        lines: Vec::new(),
        more: false,
        bare: None,
        against: None,
        signals: Vec::new(),
        retimed: None,
        via: None,
        at: None,
        stale: false,
        unfit: None,
        hand: None,
        approved: None,
        registers: None,
        unregistered: None,
    };
    Ok(match kind {
        Kind::Proposal => proposed(session, &body, doc, blank),
        Kind::Unagreed => unagreed(session, &body, doc, blank),
        Kind::Apart => (doc.here == "apart").then_some(blank),
    })
}

impl Change {
    /// The same, with what registering the hook here would do once it says what is proposed.
    pub(crate) fn registering(mut self, session: &Session, hooks: Option<&Place>) -> Answer<Self> {
        if self.against.is_none() || self.unfit.is_some() {
            return Ok(self);
        }
        let body = agents_homes::read(session, &self.file)?;
        let Some(sides) = agent_proposals::sides(session, &self.file, &body) else {
            return Ok(self);
        };
        match registering_proposed(session, &self.file, &sides.words, hooks) {
            Ok(coming) => self.registers = Some(registers(true, None, coming).without_script()),
            // No hook of this computer yet: there is nothing to say of registering it.
            Err(why) if why.code == "agentHookChangedSince" => {}
            Err(why) => self.unregistered = Some(why),
        }
        Ok(self)
    }
}

fn proposed(session: &Session, body: &str, doc: &AgentDoc, blank: Change) -> Option<Change> {
    let proposal = doc.proposal.as_deref()?;
    let sides = agent_proposals::sides(session, &blank.file, body)?;
    let Read { lines, more, bare } = read_apart(&sides.was, &sides.now);
    Some(Change {
        print: proposal.print.clone(),
        lines,
        more,
        bare,
        against: proposal.against,
        signals: proposal.signals.clone(),
        retimed: proposal.retimed.clone(),
        via: proposal.via.clone(),
        at: Some(proposal.at.clone()),
        stale: proposal.stale,
        unfit: proposal.unfit,
        ..blank
    })
}

fn unagreed(session: &Session, body: &str, doc: &AgentDoc, blank: Change) -> Option<Change> {
    let agreeing = doc.agreeing.as_ref()?;
    let was = agent_docs::approved_of(session, &blank.file, body).unwrap_or_default();
    let Read { lines, more, bare } = read_apart(was.as_bytes(), body.as_bytes());
    let signals = match doc.kind == "hook" {
        true => {
            let script = |text: &str| agents::rendered(text).unwrap_or_default();
            hook_signals::added(&script(&was), &script(body))
        }
        false => Vec::new(),
    };
    Some(Change {
        lines,
        more,
        bare,
        signals,
        hand: Some(agreeing.hand),
        approved: Some(agreeing.approved),
        ..blank
    })
}

/// What waits for the person in a document, for Tisty's own window: no plugin is told of this one.
#[tauri::command(async)]
pub fn agent_change(
    session: tauri::State<'_, Mutex<Session>>,
    file: String,
    kind: Kind,
) -> Answer<Option<Change>> {
    let mut session = held(&session);
    session.reload()?;
    agents_sync::joined_here(&mut session)?;
    let machine = agents_sync::here();
    let homes = Homes::here();
    let Some(doc) = agent_docs::card_of(&session, homes.as_ref(), &machine, &file)? else {
        return Ok(None);
    };
    change_in(&session, &file, &doc, kind)?
        .map(|one| one.registering(&session, None))
        .transpose()
}

#[cfg(test)]
#[path = "agent_changes_test.rs"]
mod tests;
