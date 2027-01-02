use std::path::Path;

use tisty_platform::{Current, Interpreters};

use super::{Approval, Kept, NotRun, Place, Rest, checked, kept, key, names};
use crate::agents::{self, HookYes, Ledger, hook_run};
use crate::event::Thing;

/// Whether a call would run now, seen from here and with nothing started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Runs,
    Paused,
    /// What it hangs from is in the trash.
    Away,
    /// The person took back the folder it runs in.
    PlaceTaken,
    /// The folder it runs in is not there, or leads somewhere else.
    PlaceGone,
    /// The distro it runs in is no longer on this computer.
    DistroGone,
    /// The copy kept is not what the person approved.
    Changed,
    NoInterpreter,
    /// There is a yes and this Tisty cannot read it. It can still be taken back.
    Unread,
}

/// One script the person approved, as they would look it over: nothing here says who wants it or what for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    pub name: String,
    /// What other programs call it with, after the path of Tisty. None is ever written again in another way.
    pub lines: Vec<String>,
    pub place: Option<Place>,
    /// The Linux distro it runs in, by its name, or by its id when nothing says its name; none runs it on this computer's own system.
    pub distro: Option<String>,
    pub seconds: Option<u32>,
    pub at: Option<jiff::Timestamp>,
    pub state: State,
}

impl Standing {
    fn of(home: &Path, approval: Approval) -> Self {
        Self {
            lines: approval
                .keys()
                .iter()
                .map(|key| format!("run-script --name {key}"))
                .collect(),
            state: state(home, &approval),
            name: approval.name,
            place: approval.place,
            distro: approval
                .distro
                .map(|one| one.called_now().unwrap_or(one.name)),
            seconds: Some(approval.seconds),
            at: Some(approval.at),
        }
    }

    fn unread(owner: &str, name: String) -> Self {
        Self {
            lines: vec![format!("run-script --name {}", key(owner, &name))],
            name,
            place: None,
            distro: None,
            seconds: None,
            at: None,
            state: State::Unread,
        }
    }
}

fn state(home: &Path, approval: &Approval) -> State {
    let mut seen = approval.clone();
    seen.place.take_if(|one| one.on_a_distros_share());
    match checked(home, &seen) {
        Ok(_) => State::Runs,
        Err(NotRun::Paused) if approval.away => State::Away,
        Err(NotRun::Paused) => State::Paused,
        Err(NotRun::Place) if approval.rest == Some(Rest::PlaceTaken) => State::PlaceTaken,
        Err(NotRun::Place) => State::PlaceGone,
        Err(NotRun::Distro) => State::DistroGone,
        Err(NotRun::NoInterpreter) => State::NoInterpreter,
        Err(NotRun::Changed | NotRun::Within | NotRun::Io(_)) => State::Changed,
    }
}

/// What other programs name one of its lines by, while the yes to it holds as it was given. One the person stopped, alone
/// or with its plugin, or whose thing is in the trash, still has it: calling it runs nothing meanwhile. Otherwise, why it
/// would not run, or nothing when that line has no yes.
pub fn approved_key(
    home: &Path,
    owner: &str,
    name: &str,
    line: Option<&str>,
) -> Result<String, Option<State>> {
    let mut one = match kept(home, owner, name) {
        Kept::Here(one) => one,
        Kept::Unread => return Err(Some(State::Unread)),
        Kept::Absent => return Err(None),
    };
    one.away = false;
    one.rest
        .take_if(|rest| matches!(rest, Rest::Paused | Rest::Off));
    let said = one.line(line).ok_or(None)?.name;
    let key = match line {
        Some(_) => format!("{}:{said}", one.key()),
        None => one.key(),
    };
    match state(home, &one) {
        State::Runs => Ok(key),
        state => Err(Some(state)),
    }
}

/// What a script says it is of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Of {
    pub name: String,
    pub of: Option<Thing>,
    /// Whether the person stopped it, alone or with its owner.
    pub rests: bool,
    pub in_a_distro: bool,
}

/// What each script of this owner is of. One that does not read says nothing.
pub fn each_of(home: &Path, owner: &str) -> Vec<Of> {
    names(home, owner)
        .into_iter()
        .filter_map(|name| {
            let one = match kept(home, owner, &name) {
                Kept::Here(one) => Some(one),
                Kept::Unread => None,
                Kept::Absent => return None,
            };
            Some(Of {
                name,
                rests: one.as_ref().is_some_and(|one| one.rest.is_some()),
                in_a_distro: one.as_ref().is_some_and(|one| one.distro.is_some()),
                of: one.and_then(|one| one.manner.of),
            })
        })
        .collect()
}

/// Every yes of this owner, by name.
pub fn standing(home: &Path, owner: &str) -> Vec<Standing> {
    names(home, owner)
        .into_iter()
        .filter_map(|name| match kept(home, owner, &name) {
            Kept::Here(approval) => Some(Standing::of(home, *approval)),
            Kept::Unread => Some(Standing::unread(owner, name)),
            Kept::Absent => None,
        })
        .collect()
}

/// A yes given before `run-script` was there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Earlier {
    /// The distro it runs in by its id, which is what tells it from another of the same name.
    pub distro_id: Option<String>,
    /// The programs it was approved for, as Tisty writes them down.
    pub callers: Vec<String>,
    pub standing: Standing,
}

/// The yeses given before `run-script` was there, on this computer and in its distros. They keep the line, the copy and
/// the words they had: they are only read here.
pub fn earlier(data: &Path, here: &str) -> Vec<Earlier> {
    let mine = Ledger::mine(data, here).into_iter().map(|one| (one, None));
    let distros = Ledger::distros(data)
        .into_iter()
        .filter_map(|id| Some((Ledger::of_distro(data, here, &id)?, Some(id))));
    let mut all: Vec<Earlier> = mine
        .chain(distros)
        .flat_map(|(ledger, id)| {
            let scripts = ledger.scripts(data);
            let there = id.as_ref().and_then(|id| Current.distro_named(id));
            let gone = id.is_some() && (there.is_none() || ledger.reach().is_none());
            let distro = there
                .or_else(|| ledger.reach().map(|reach| reach.name.clone()))
                .or_else(|| id.clone());
            ledger
                .hooks()
                .map(|(_, yes)| Earlier {
                    distro_id: id.clone(),
                    callers: yes.agents.clone(),
                    standing: Standing {
                        name: yes.name.clone(),
                        lines: earlier_lines(yes, id.as_deref()),
                        place: None,
                        distro: distro.clone(),
                        seconds: Some(yes.timeout),
                        at: None,
                        state: match gone {
                            true => State::DistroGone,
                            false => earlier_state(&scripts, yes, id.is_some()),
                        },
                    },
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let order = |one: &Earlier| (one.standing.distro.clone(), one.standing.name.clone());
    all.sort_by_key(order);
    all
}

fn earlier_lines(yes: &HookYes, distro: Option<&str>) -> Vec<String> {
    let mut callers: Vec<&str> = yes
        .agents
        .iter()
        .map(|one| one.split_once('@').map_or(one.as_str(), |(base, _)| base))
        .collect();
    callers.sort_unstable();
    callers.dedup();
    callers
        .into_iter()
        .map(|caller| {
            let line = format!("run-hook --name {} --agent {caller}", yes.name);
            match distro {
                Some(id) => format!("{line} --wsl {id}"),
                None => line,
            }
        })
        .collect()
}

fn earlier_state(scripts: &Path, yes: &HookYes, in_a_distro: bool) -> State {
    if agents::script_kept(scripts, yes).is_none() {
        return State::Changed;
    }
    // What a distro has is known only by starting it, and looking starts nothing.
    let runs = in_a_distro
        || agents::extension(&yes.name).is_some_and(|ending| hook_run::interpreter(ending).is_ok());
    match runs {
        true => State::Runs,
        false => State::NoInterpreter,
    }
}

#[cfg(test)]
#[path = "standing_test.rs"]
mod tests;
