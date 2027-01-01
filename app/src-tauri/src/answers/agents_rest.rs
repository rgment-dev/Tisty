use std::collections::BTreeSet;
use std::sync::Mutex;

use tisty_core::Op;
use tisty_core::api::syncing::agents::{self, Card, Gate, Ledger, Standing};

use super::agents_homes::cannot;
use super::agents_ledger;
use super::agents_sync::{
    Look, Rounded, agents_write, docs_in, found_here, gated, gathered, joined_here, looked,
    loose_in, marked_led, paused_said, root_of, round_here, said, tree, unled,
};
use super::{agents_homes, cursor_copies, tisty_skills, user_hooks};
use crate::session::{Aside, Reads};
use crate::wiring::agents::{self as places, Homes, Placed};
use crate::{Answer, Session, held};

// An assistant's proposal arrives in the log alone, so the log is read again first.
pub(super) fn seen_joined(session: &Mutex<Session>) -> Answer<Aside> {
    crate::session::caught_up(session)?;
    let mut session = held(session);
    joined_here(&mut session)?;
    Ok(Aside::of(&session))
}

pub(super) fn looked_apart(session: &Mutex<Session>, homes: &Homes, here: &str) -> Answer<Look> {
    let found = found_here(homes);
    let seen = gathered(&seen_joined(session)?, here);
    Ok(looked(&seen, homes, &found))
}

/// A round that reads the disk with the session let go, and takes it only when there is something to write.
pub(crate) fn round_apart(session: &Mutex<Session>, homes: &Homes, here: &str) -> Answer<Rounded> {
    crate::session::caught_up(session)?;
    let before = Aside::of(&held(session));
    if !agents_write(&before) {
        return Ok(Rounded::default());
    }
    let seen = {
        let mut session = held(session);
        joined_here(&mut session)?;
        Aside::of(&session)
    };
    let ledger = agents_ledger::open(seen.paths(), here);
    if let Some(round) = at_rest(&seen, homes, &ledger) {
        if ledger.hooks().next().is_some() {
            let _alone = held(session);
            user_hooks::renamed(&agents_ledger::open(seen.paths(), here));
        }
        return Ok(round);
    }
    let mut session = held(session);
    session.reload()?;
    round_here(&mut session, homes, here)
}

// Tags an earlier build took from an assistant's words go; the approval stays, since it goes by print.
pub(super) fn untagged(session: &mut Session) {
    for (file, body) in tagged(session) {
        session.reread(&file, &body);
    }
}

fn tagged(session: &impl Reads) -> Vec<(String, String)> {
    let state = session.state();
    let Some(root) = root_of(state) else {
        return Vec::new();
    };
    let docs = session.paths().docs();
    docs_in(state, &tree(state, root))
        .into_iter()
        .filter(|one| !one.tags.is_empty())
        .filter_map(|one| {
            let body = tisty_core::api::documents::docs::read(&docs, &one.file).ok()?;
            Card::of(&body)?;
            Some((one.file.clone(), body))
        })
        .collect()
}

// Only the body the log names, read without its card, lets a proposal go: one behind the log may still get it back.
pub(super) fn uncarded_let_go(session: &mut Session) -> Answer<()> {
    let ops = uncarded(session);
    if ops.is_empty() {
        return Ok(());
    }
    session.commit_all(ops).map_err(cannot)
}

fn uncarded(session: &impl Reads) -> Vec<Op> {
    let (state, docs) = (session.state(), session.paths().docs());
    let held = agents::holding(state);
    state
        .proposals
        .iter()
        .filter_map(|(id, waiting)| {
            let kept = state.docs.get(id)?;
            if !held(kept) || state.held_away(kept) {
                return None;
            }
            let body = tisty_core::api::documents::docs::read(&docs, &kept.file).ok()?;
            let as_logged = kept.print.as_deref()
                == Some(tisty_core::api::documents::docs::print_of_text(&body).as_str());
            (as_logged && Card::of(&body).is_none()).then(|| Op::DocProposal {
                id: *id,
                d: tisty_core::event::Proposal {
                    body: None,
                    base: None,
                    settles: Some(waiting.print.clone()),
                    taken: false,
                },
            })
        })
        .collect()
}

/// How each file stands, when a round over them would write nothing.
pub(super) fn standings(
    session: &impl Reads,
    ledger: &Ledger,
    placed: &[Placed],
) -> Option<Vec<Standing>> {
    let data = session.paths().data();
    placed
        .iter()
        .map(|one| {
            let standing = agents::at_rest(data, ledger, &one.target)?;
            let led = one.lead_in.as_ref().is_none_or(|lead| {
                agents::led_at_rest(ledger, &lead.target, &lead.line, lead.key())
            });
            (led || !matches!(standing, Standing::UpToDate)).then_some(standing)
        })
        .collect()
}

/// What a round notes of the documents before it writes any. Gives back whether anything was new, and where they go.
pub(crate) fn noted(homes: &Homes, gate: &Gate, ledger: &mut Ledger) -> (bool, Vec<Placed>) {
    let was = ledger.clone();
    ledger.taken_all(gate.admitted().iter().map(agents::Admitted::file));
    agents_homes::let_in(gate, ledger);
    ledger.wait_all(gate.unclaimed());
    let placed = places::targets(homes, gate, ledger);
    let new = marked_led(ledger, &placed) || *ledger != was;
    (new, placed)
}

/// Only what a round goes to: a file that waits for the line that names it is left out.
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn going_to(homes: &Homes, gate: &Gate, ledger: &Ledger) -> Vec<agents::Target> {
    let led = |one: &Placed| !one.lead_in.as_ref().is_some_and(|lead| unled(ledger, lead));
    let all = places::targets(homes, gate, ledger).into_iter().filter(led);
    all.map(|one| one.target).collect()
}

/// What a round would say when it would write nothing, or none when it has something to write: most have not, and to
/// know it every document of Agents and every agent's file is read, so it is asked of a photo of the session.
pub(super) fn at_rest(session: &impl Reads, homes: &Homes, ledger: &Ledger) -> Option<Rounded> {
    let gate = gated(session, ledger);
    let settled = tagged(session).is_empty()
        && uncarded(session).is_empty()
        && agents_homes::settled(session, homes, ledger, &gate)
        && user_hooks::none_retired(session, &gate, ledger);
    if !settled {
        return None;
    }
    let mut now = ledger.clone();
    let (new, placed) = noted(homes, &gate, &mut now);
    if new {
        return None;
    }
    let rooted = root_of(session.state()).is_some();
    let loose = loose_in(homes, &gate, ledger, &placed, rooted)
        .into_iter()
        .map(|(one, _)| one)
        .collect();
    let placing: BTreeSet<String> = placed
        .iter()
        .map(|one| agents::path_key(&one.target.at))
        .collect();
    let (paused, going): (Vec<Placed>, Vec<Placed>) = placed
        .into_iter()
        .partition(|one| one.lead_in.as_ref().is_some_and(|lead| unled(ledger, lead)));
    let out = said(&going, &standings(session, ledger, &going)?);
    let goes = cursor_copies::any_leaving(homes, &gate, ledger, &placing, &out.told)
        || tisty_skills::any_retired(ledger, || going.iter().chain(&paused).cloned().collect());
    (!goes).then(|| paused_said(out, &paused, loose))
}

#[cfg(test)]
#[path = "agents_rest_test.rs"]
pub(crate) mod tests;
