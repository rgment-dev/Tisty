use std::collections::BTreeSet;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::Value;
use tisty_core::api::syncing::agents::{self, Ledger};
use tisty_plugin::bridge::{Kind, Method, Target, holds, reaches};
use tisty_plugin::calls::agents::cards::{AgentChanges, AgentDoc};
use tisty_plugin::calls::agents::meters::AgentsMeters;
use tisty_plugin::calls::agents::rows::{AgentWhom, AgentsReaders, AgentsWaiting, HookAgent};
use tisty_plugin::calls::agents::{
    AgentWaits, AgentsCheck, AgentsGet, AgentsGetChanges, AgentsGetMeters, AgentsGetReaders,
    AgentsGetWaiting, AgentsList, AgentsListDrafts, AgentsOpenImport, AgentsPlanSkill,
    AgentsResolveChange, AgentsResolveDraft,
};
use tisty_plugin::calls::{Fault, Listed, json, read};
use tisty_plugin::manifest::Root;
use tisty_plugin::record::Installed;

use crate::answers::agent_changes::{Change, Kind as Waits, change_in};
use crate::answers::{
    agent_docs, agent_drafts, agent_rows, agent_skills, agents_readers, agents_sync,
    agents_takeable, skill_meter, user_hooks,
};
use crate::plugin_bridge::{Refused, lacks};
use crate::plugins::door::reach::doc_reached;
use crate::session::{Aside, Reads};
use crate::wiring::agents::Homes;
use crate::{Session, held};
use named_places::place_named;

#[path = "plugin_agents_entry.rs"]
pub mod entry;
#[path = "plugin_agents_header.rs"]
pub(crate) mod header;
#[path = "plugin_agents_hooks.rs"]
pub mod hooks;
#[path = "plugin_agents_marking.rs"]
mod marking;
#[path = "plugin_agents_places.rs"]
pub(crate) mod named_places;
#[path = "plugin_agents_resolve.rs"]
pub mod resolve;
#[path = "plugin_agents_syncing.rs"]
mod syncing;
#[path = "plugin_agents_tickets.rs"]
mod tickets;
#[path = "plugin_agents_told.rs"]
mod told;
#[path = "plugin_agents_trying.rs"]
pub mod trying;
#[path = "plugin_agents_write.rs"]
pub mod write;

pub const fn answers(method: Method) -> bool {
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
    let consented = Ledger::open(session.paths().data(), here).consented();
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

pub fn call(
    session: &Mutex<Session>,
    record: &Installed,
    method: Method,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Fault> {
    if hooks::answers(method) {
        return unless_stopped(stopped, || hooks::call(session, record, method, args));
    }
    let homes = agents_sync::homes().map_err(|_| Refused::Failed)?;
    unless_stopped(stopped, || {
        answered(session, record, &homes, &agents_sync::here(), method, args)
    })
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

fn answered(
    session: &Mutex<Session>,
    record: &Installed,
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
            files_told(&seen, record)?;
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
            json(&Listed::whole(told::rows(&rows(session, record, only))?))?
        }
        Method::AgentsGetWaiting => {
            let AgentsGetWaiting {} = read(args)?;
            let seen = Aside::of(&held(session));
            files_told(&seen, record)?;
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
            files_told(&seen, record)?;
            let named = Named::of(&rows(session, record, None));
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
            files_told(&held(session), record)?;
            let from = from.0.map(level);
            let plan = agent_skills::planned(session, homes, name.as_str(), from, level(to));
            json(&Listed::whole(told::plan(&plan, |at| {
                place_named(homes, at)
            })?))?
        }
        Method::AgentsGetMeters => {
            let AgentsGetMeters { period } = read(args)?;
            let named = Named::of(&rows(session, record, None));
            let mut skills = skill_meter::skill_meters(session, homes, here);
            skills.retain(|one| named.skills.contains(&one.skill));
            json(&AgentsMeters {
                hooks: told::hook_meters(&hooks_told(
                    user_hooks::hook_meters(session, marking::period(period.0), None),
                    record,
                    &named,
                ))?,
                skills: told::skill_meters(&skills)?,
                counts_skills: held(session).config.skill_use(),
            })?
        }
        Method::AgentsGet => {
            let AgentsGet { id } = read(args)?;
            json(&card(session, record, homes, here, id.as_str())?)?
        }
        Method::AgentsGetDiff | Method::AgentsGetCopy | Method::AgentsKeep => {
            resolve::answered(session, record, homes, here, method, args)?
        }
        Method::AgentsListDrafts => {
            let AgentsListDrafts {} = read(args)?;
            let seen = caught_up_for(session, record)?;
            json(&Listed::whole(told::drafts(&agent_drafts::told(&seen))?))?
        }
        Method::AgentsResolveDraft => {
            let AgentsResolveDraft {
                id,
                print,
                leaning: _,
            } = read(args)?;
            let seen = caught_up_for(session, record)?;
            let draft =
                agent_drafts::draft_of(&seen, Some(homes), id.as_str()).ok_or(Refused::Missing)?;
            if draft.print != print.as_str() {
                return Err(Refused::Changed.into());
            }
            json(&draft)?
        }
        Method::AgentsGetChanges => {
            let AgentsGetChanges { id } = read(args)?;
            waiting(session, record, homes, here, id.as_str(), |waits| {
                json(&AgentChanges {
                    proposal: told::words(waits.in_it(Waits::Proposal)?)?,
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
            waiting(session, record, homes, here, id.as_str(), |waits| {
                let change = waits.in_it(kind)?.ok_or(Refused::Missing)?;
                if change.print != print.as_str() {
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
        Method::AgentsRunSync => syncing::checked(&held(session), record, here, args)?,
        Method::AgentsSetSync => syncing::turning(&held(session), record, homes, here, args)?,
        one if write::answers(one) => write::answered(session, record, homes, here, one, args)?,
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
    record: &Installed,
    homes: &Homes,
    here: &str,
    file: &str,
    told: impl FnOnce(&Waiting) -> Result<Value, Refused>,
) -> Result<Value, Refused> {
    let mut session = held(session);
    session.reload().map_err(|_| Refused::Failed)?;
    if !hooks::reached(&session, record, file) {
        return Err(Refused::Missing);
    }
    let card = agent_docs::card_of(&session, Some(homes), here, file);
    told(&Waiting {
        session: &session,
        file,
        card: card.map_err(|_| Refused::Failed)?,
    })
}

const fn level(whom: AgentWhom) -> &'static str {
    match whom {
        AgentWhom::Global => agents::GLOBAL,
        AgentWhom::Claude => "claude",
        AgentWhom::Shared => "codex",
    }
}

// Where the assistants keep their files is let known only to who reads AGENTS.
fn files_told(session: &impl Reads, record: &Installed) -> Result<(), Refused> {
    let folder = agents_sync::root_of(session.state()).map(|at| at.to_string());
    let target = Target::Doc {
        folders: folder.as_slice(),
        root: Some(Root::Agents),
        held_back: false,
        kind: Kind::DOC,
    };
    match reaches(record, "docs.read", target) {
        true => Ok(()),
        false => Err(lacks::of(record, "docs.read")),
    }
}

fn caught_up_for(session: &Mutex<Session>, record: &Installed) -> Result<Aside, Refused> {
    files_told(&held(session), record)?;
    crate::session::caught_up(session).map_err(|_| Refused::Failed)?;
    Ok(Aside::of(&held(session)))
}

// The first yes to Agents is Tisty's own to ask for: a plugin only opens the dialog that comes after it.
fn importing(session: &Session, here: &str, args: &Value) -> Result<Value, Fault> {
    let AgentsOpenImport { again: _ } = read(args)?;
    let ledger = Ledger::open(session.paths.data(), here);
    match said_yes(session, &ledger) {
        true => {
            kept_up(session)?;
            Ok(Value::Null)
        }
        false => Err(Refused::AgentsOff.into()),
    }
}

fn said_yes(session: &Session, ledger: &Ledger) -> bool {
    agents_sync::root_of(&session.state).is_some() && ledger.consented()
}

// With nobody keeping the folder, what the person approves here would be written once and never brought up to date.
fn kept_up(session: &Session) -> Result<(), Refused> {
    match agents_sync::agents_write(session) {
        true => Ok(()),
        false => Err(Refused::AgentsOff),
    }
}

fn card(
    session: &Mutex<Session>,
    record: &Installed,
    homes: &Homes,
    here: &str,
    file: &str,
) -> Result<Option<AgentDoc>, Refused> {
    crate::session::caught_up(session).map_err(|_| Refused::Failed)?;
    let seen = Aside::of(&held(session));
    let may = |file: &str| {
        let mut all = seen.state().docs.values();
        all.any(|kept| kept.file == file && doc_reached(seen.state(), record, kept))
    };
    if !may(file) {
        return Err(Refused::Missing);
    }
    let card = agent_docs::card_naming(session, &seen, homes, here, file, &may);
    let Some(card) = card.map_err(|_| Refused::Failed)? else {
        return Ok(None);
    };
    told::card(&card, |at| place_named(homes, at)).map(Some)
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
    record: &Installed,
    named: &Named,
) -> Vec<user_hooks::HookMeter> {
    hooks.retain(|one| {
        one.file
            .as_ref()
            .is_some_and(|file| named.files.contains(file))
    });
    if !holds(record, Method::PlatformListWsl.permission()) {
        for one in &mut hooks {
            one.meter.seats.clear();
        }
    }
    hooks
}

fn rows(
    session: &Mutex<Session>,
    record: &Installed,
    only: Option<Vec<String>>,
) -> Vec<agent_rows::Row> {
    let ((docs, files), shared) = {
        let session = held(session);
        let reached: BTreeSet<&str> = session
            .state
            .docs
            .values()
            .filter(|kept| doc_reached(&session.state, record, kept))
            .map(|kept| kept.file.as_str())
            .collect();
        let (docs, mut files) = agent_rows::listed(&session);
        files.retain(|file| reached.contains(file.as_str()));
        ((docs, files), agent_rows::shared(&session))
    };
    agent_rows::rows(&docs, &agent_rows::asked_for(files, only), &shared)
}

#[cfg(test)]
#[path = "plugin_agents_test.rs"]
pub(crate) mod tests;
