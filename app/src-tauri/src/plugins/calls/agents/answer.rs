use std::collections::BTreeSet;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::Value;
use tisty_core::api::documents::awaiting::Name;
use tisty_core::api::syncing::agents::{self, Ledger};
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::agents::cards::{AgentChanges, AgentDoc};
use tisty_plugin::calls::agents::meters::AgentsMeters;
use tisty_plugin::calls::agents::rows::{AgentsReaders, AgentsWaiting, HookAgent};
use tisty_plugin::calls::agents::{
    AgentWaits, AgentsCheck, AgentsGet, AgentsGetChanges, AgentsGetMeters, AgentsGetReaders,
    AgentsGetWaiting, AgentsList, AgentsListDrafts, AgentsOpenImport, AgentsPlanSkill,
    AgentsResolveChange, AgentsResolveDraft,
};
use tisty_plugin::calls::{Fault, Listed, json, read};

use crate::answers::agent_changes::{Change, Kind as Waits, change_in};
use crate::answers::agents_ledger;
use crate::answers::{
    agent_docs, agent_drafts, agent_rows, agent_skills, agents_readers, agents_sync,
    agents_takeable, skill_meter, user_hooks,
};
use crate::plugin_bridge::Refused;
use crate::plugins::Pass;
use crate::plugins::asking::agents::wording::level;
use crate::plugins::asking::agents::write::{self, kept_up};
use crate::plugins::asking::agents::{entry, hooks, resolve, trying};
use crate::plugins::kept::agent_places::place_named;
use crate::plugins::kept::waiting_prints::print_with_key;
use crate::session::{Aside, Reads};
use crate::wiring::agents::Homes;
use crate::{Session, held, wiring};

use super::{marking, syncing, told};

const READ: &str = "docs.read";

pub(crate) const fn answers(method: Method) -> bool {
    write::answers(method)
        || hooks::answers(method)
        || matches!(
            method,
            Method::AgentsCheck
                | Method::AgentsList
                | Method::AgentsGetWaiting
                | Method::AgentsGetReaders
                | Method::AgentsPlanSkill
                | Method::AgentsGetMeters
                | Method::AgentsGet
                | Method::AgentsGetDiff
                | Method::AgentsGetCopy
                | Method::AgentsKeep
                | Method::AgentsGetChanges
                | Method::AgentsResolveChange
                | Method::AgentsOpenImport
                | Method::AgentsListDrafts
                | Method::AgentsResolveDraft
                | Method::AgentsRunSync
                | Method::AgentsSetSync
        )
}

#[derive(Debug, Serialize)]
struct Stands {
    #[serde(flatten)]
    stance: agents_sync::Stance,
    home: Option<String>,
    #[serde(rename = "doorOpen")]
    door_open: bool,
    #[serde(rename = "hookAgents")]
    hook_agents: Vec<HookAgent>,
}

fn hook_agents(session: &impl Reads, here: &str) -> Vec<HookAgent> {
    let consented = agents_ledger::open(session.paths(), here).consented();
    crate::wiring::hook_agents(consented)
        .into_iter()
        .map(|(id, name, connected)| HookAgent {
            id,
            name,
            connected,
        })
        .collect()
}

// This computer's own folder in AGENTS, once it is there.
fn own_folder(session: &impl Reads) -> Option<String> {
    let root = agents_sync::root_of(session.state())?;
    let (at, unmade) = agents::computer_folder(session.state(), root, session.device());
    unmade.is_none().then(|| at.to_string())
}

pub(crate) fn answer(
    session: &Mutex<Session>,
    pass: &Pass,
    method: Method,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Fault> {
    if hooks::answers(method) {
        return unless_stopped(stopped, || hooked(session, pass, method, args));
    }
    let homes = agents_sync::homes().map_err(|_| Refused::Failed)?;
    unless_stopped(stopped, || {
        answered(session, pass, &homes, &agents_sync::here(), method, args)
    })
}

fn hooked(
    session: &Mutex<Session>,
    pass: &Pass,
    method: Method,
    args: &Value,
) -> Result<Value, Fault> {
    match method {
        Method::AgentsRunHook => trying::answered(session, pass, args),
        Method::AgentsSetHookEntry => entry::call(session, pass, args),
        Method::AgentsSetMeterMark => marking::call(session, pass, args),
        _ => {
            let place = wiring::hooks_place(None).map_err(|_| Refused::Failed)?;
            hooks::answered(session, pass, &place, method, args)
        }
    }
}

fn unless_stopped(
    stopped: &dyn Fn() -> bool,
    work: impl FnOnce() -> Result<Value, Fault>,
) -> Result<Value, Fault> {
    if stopped() {
        return Err(Refused::Cancelled.into());
    }
    let said = work()?;
    match stopped() {
        true => Err(Refused::Cancelled.into()),
        false => Ok(said),
    }
}

pub(super) fn answered(
    session: &Mutex<Session>,
    pass: &Pass,
    homes: &Homes,
    here: &str,
    method: Method,
    args: &Value,
) -> Result<Value, Fault> {
    Ok(match method {
        Method::AgentsCheck => {
            let AgentsCheck {} = read(args)?;
            let (seen, door_open) = {
                let session = held(session);
                (Aside::of(&session), session.config.agent_id.is_some())
            };
            files_told(&seen, pass)?;
            json(&told::state(&Stands {
                stance: agents_sync::stance(&seen, homes, here),
                home: own_folder(&seen),
                door_open,
                hook_agents: hook_agents(&seen, here),
            })?)?
        }
        Method::AgentsList => {
            let AgentsList { only } = read(args)?;
            let only = only.0.map(|all| all.into_iter().collect());
            json(&Listed::whole(told::rows(&rows(session, pass, only))?))?
        }
        Method::AgentsGetWaiting => {
            let AgentsGetWaiting {} = read(args)?;
            let seen = Aside::of(&held(session));
            files_told(&seen, pass)?;
            json(&AgentsWaiting {
                files: agents_takeable::takeable(&seen, homes, here)
                    .map(|all| all.iter().map(|at| place_named(homes, at)).collect()),
                fresh: 0,
                memories: agents_takeable::memory_waiting(&seen, homes, here)
                    .iter()
                    .map(ToString::to_string)
                    .collect(),
            })?
        }
        Method::AgentsGetReaders => {
            let AgentsGetReaders {} = read(args)?;
            let seen = Aside::of(&held(session));
            files_told(&seen, pass)?;
            let named = Named::of(&rows(session, pass, None));
            let mut readers = agents_readers::readers_said(&seen, homes, here);
            for one in &mut readers {
                one.folder = place_named(homes, &one.folder);
                one.clashes.retain(|skill| named.skills.contains(skill));
            }
            let mut short = agent_skills::short_here(&seen, homes, here);
            short.retain(|one| named.files.contains(&one.file));
            json(&AgentsReaders {
                readers: told::readers(&readers)?,
                short: told::short(&short)?,
            })?
        }
        Method::AgentsPlanSkill => {
            let AgentsPlanSkill { name, from, to } = read(args)?;
            files_told(&held(session), pass)?;
            let from = from.0.map(level);
            let plan = agent_skills::planned(session, homes, name.as_str(), from, level(to));
            json(&Listed::whole(told::plan(&plan, |at| {
                place_named(homes, at)
            })?))?
        }
        Method::AgentsGetMeters => {
            let AgentsGetMeters { period } = read(args)?;
            let named = Named::of(&rows(session, pass, None));
            let mut skills = skill_meter::skill_meters(session, homes, here);
            skills.retain(|one| named.skills.contains(&one.skill));
            json(&AgentsMeters {
                hooks: told::hook_meters(&hooks_told(
                    user_hooks::hook_meters(session, marking::period(period.0), None),
                    pass,
                    &named,
                ))?,
                skills: told::skill_meters(&skills)?,
                counts_skills: held(session).config.skill_use(),
            })?
        }
        Method::AgentsGet => {
            let AgentsGet { id } = read(args)?;
            json(&card(session, pass, homes, here, id.as_str())?)?
        }
        Method::AgentsGetDiff | Method::AgentsGetCopy | Method::AgentsKeep => {
            resolve::answered(session, pass, homes, here, method, args)?
        }
        Method::AgentsListDrafts => {
            let AgentsListDrafts {} = read(args)?;
            let seen = caught_up_for(session, pass)?;
            let drafts = told::drafts(&agent_drafts::told(&seen), |id, print| {
                draft_print(&seen, id, print).unwrap_or_default()
            });
            json(&Listed::whole(drafts?))?
        }
        Method::AgentsResolveDraft => {
            let AgentsResolveDraft {
                id,
                print,
                leaning: _,
            } = read(args)?;
            let seen = caught_up_for(session, pass)?;
            let draft =
                agent_drafts::draft_of(&seen, Some(homes), id.as_str()).ok_or(Refused::Missing)?;
            if draft_print(&seen, id.as_str(), &draft.print)? != print.as_str() {
                return Err(Refused::Changed.into());
            }
            json(&draft)?
        }
        Method::AgentsGetChanges => {
            let AgentsGetChanges { id } = read(args)?;
            waiting(session, pass, homes, here, id.as_str(), |waits| {
                let mut proposal = told::words(waits.in_it(Waits::Proposal)?)?;
                if let Some(one) = &mut proposal {
                    one.print =
                        change_print(waits.session, waits.file, &one.print).unwrap_or_default();
                }
                json(&AgentChanges {
                    proposal,
                    unagreed: told::words(waits.in_it(Waits::Unagreed)?)?,
                })
            })?
        }
        Method::AgentsResolveChange => {
            let AgentsResolveChange {
                id,
                kind,
                print,
                leaning: _,
            } = read(args)?;
            let kind = match kind {
                AgentWaits::Proposal => Waits::Proposal,
                AgentWaits::Unagreed => Waits::Unagreed,
                AgentWaits::Apart => Waits::Apart,
            };
            waiting(session, pass, homes, here, id.as_str(), |waits| {
                let change = waits.in_it(kind)?.ok_or(Refused::Missing)?;
                let now = match kind {
                    Waits::Proposal => change_print(waits.session, waits.file, &change.print)?,
                    // These two are the words of the document itself, by the print agents.get gives them.
                    Waits::Unagreed | Waits::Apart => change.print.clone(),
                };
                if now != print.as_str() {
                    return Err(Refused::Changed);
                }
                // A proposal on a locked document can still be discarded, and the window offers no more.
                if change.locked && kind != Waits::Proposal {
                    return Err(Refused::Locked);
                }
                let change = change.registering(waits.session, None);
                json(&change.map_err(|_| Refused::Failed)?)
            })?
        }
        Method::AgentsOpenImport => importing(&held(session), here, args)?,
        Method::AgentsRunSync => syncing::checked(&held(session), pass, here, args)?,
        Method::AgentsSetSync => syncing::turning(&held(session), pass, homes, here, args)?,
        one if write::answers(one) => write::answered(session, pass, homes, here, one, args)?,
        _ => return Err(Refused::Unknown.into()),
    })
}

struct Waiting<'a> {
    session: &'a Session,
    file: &'a str,
    card: Option<agent_docs::AgentDoc>,
}

impl Waiting<'_> {
    fn in_it(&self, kind: Waits) -> Result<Option<Change>, Refused> {
        let Some(card) = &self.card else {
            return Ok(None);
        };
        change_in(self.session, self.file, card, kind).map_err(|_| Refused::Failed)
    }
}

fn waiting(
    session: &Mutex<Session>,
    pass: &Pass,
    homes: &Homes,
    here: &str,
    file: &str,
    told: impl FnOnce(&Waiting) -> Result<Value, Refused>,
) -> Result<Value, Refused> {
    let mut session = held(session);
    session.reload().map_err(|_| Refused::Failed)?;
    if !hooks::reached(&session, pass, file) {
        return Err(Refused::Missing);
    }
    let card = agent_docs::card_of(&session, Some(homes), here, file);
    told(&Waiting {
        session: &session,
        file,
        card: card.map_err(|_| Refused::Failed)?,
    })
}

// Where the assistants keep their files is let known only to who reads AGENTS.
pub(super) fn files_told(session: &impl Reads, pass: &Pass) -> Result<(), Refused> {
    let folder = agents_sync::root_of(session.state()).map(|at| at.to_string());
    match pass.in_agents(folder.into_iter().collect(), READ) {
        true => Ok(()),
        false => Err(pass.lacks(READ)),
    }
}

fn caught_up_for(session: &Mutex<Session>, pass: &Pass) -> Result<Aside, Refused> {
    files_told(&held(session), pass)?;
    crate::session::caught_up(session).map_err(|_| Refused::Failed)?;
    Ok(Aside::of(&held(session)))
}

// The first yes to Agents is Tisty's own to ask for: a plugin only opens the dialog that comes after it.
fn importing(session: &Session, here: &str, args: &Value) -> Result<Value, Fault> {
    let AgentsOpenImport { again: _ } = read(args)?;
    let ledger = agents_ledger::open(&session.paths, here);
    match said_yes(session, &ledger) {
        true => {
            kept_up(session)?;
            Ok(Value::Null)
        }
        false => Err(Refused::AgentsOff.into()),
    }
}

pub(super) fn said_yes(session: &Session, ledger: &Ledger) -> bool {
    agents_sync::root_of(&session.state).is_some() && ledger.consented()
}

fn card(
    session: &Mutex<Session>,
    pass: &Pass,
    homes: &Homes,
    here: &str,
    file: &str,
) -> Result<Option<AgentDoc>, Refused> {
    crate::session::caught_up(session).map_err(|_| Refused::Failed)?;
    let seen = Aside::of(&held(session));
    let may = |file: &str| {
        let mut all = seen.state().docs.values();
        all.any(|kept| kept.file == file && pass.reads(seen.state(), kept))
    };
    if !may(file) {
        return Err(Refused::Missing);
    }
    let card = agent_docs::card_naming(session, &seen, homes, here, file, &may);
    let Some(card) = card.map_err(|_| Refused::Failed)? else {
        return Ok(None);
    };
    let mut card = told::card(&card, |at| place_named(homes, at))?;
    if let Some(one) = &mut card.proposal {
        one.print = change_print(&seen, file, &one.print).unwrap_or_default();
    }
    Ok(Some(card))
}

// With no key that can be read, each is told with no print, and none opens by one.
fn change_print(session: &impl Reads, file: &str, print: &str) -> Result<String, Refused> {
    let mut docs = session.state().docs.values();
    let doc = docs.find(|one| one.file == file).ok_or(Refused::Missing)?;
    print_with_key(session.paths(), &Name::AgentChange(doc.id), print)
}

fn draft_print(session: &impl Reads, id: &str, print: &str) -> Result<String, Refused> {
    let id = id.parse().map_err(|_| Refused::Missing)?;
    print_with_key(session.paths(), &Name::AgentDraft(id), print)
}

#[derive(Debug, Default)]
struct Named {
    files: BTreeSet<String>,
    skills: BTreeSet<String>,
}

impl Named {
    fn of(rows: &[agent_rows::Row]) -> Self {
        Self {
            files: rows.iter().map(|one| one.file.clone()).collect(),
            skills: rows
                .iter()
                .filter_map(|one| one.shown.skill.clone())
                .collect(),
        }
    }
}

fn hooks_told(
    mut hooks: Vec<user_hooks::HookMeter>,
    pass: &Pass,
    named: &Named,
) -> Vec<user_hooks::HookMeter> {
    hooks.retain(|one| {
        one.file
            .as_ref()
            .is_some_and(|file| named.files.contains(file))
    });
    if !pass.holds(Method::PlatformListWsl.permission()) {
        for one in &mut hooks {
            one.meter.seats.clear();
        }
    }
    hooks
}

fn rows(session: &Mutex<Session>, pass: &Pass, only: Option<Vec<String>>) -> Vec<agent_rows::Row> {
    let ((docs, files), shared) = {
        let session = held(session);
        let reached: BTreeSet<&str> = session
            .state
            .docs
            .values()
            .filter(|kept| pass.reads(&session.state, kept))
            .map(|kept| kept.file.as_str())
            .collect();
        let (docs, mut files) = agent_rows::listed(&session);
        files.retain(|file| reached.contains(file.as_str()));
        ((docs, files), agent_rows::shared(&session))
    };
    agent_rows::rows(&docs, &agent_rows::asked_for(files, only), &shared)
}

#[cfg(test)]
#[path = "answer_test.rs"]
pub(crate) mod tests;
