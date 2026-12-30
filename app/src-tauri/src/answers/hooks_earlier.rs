use std::path::{Path, PathBuf};

use tisty_core::api::syncing::agents::{self, HookYes, Ledger};
use tisty_platform::{Current, Interpreters};

use super::{agents_sync, hooks_original};
use crate::wiring::hook_calls::{self, Before, Calls};
use crate::wiring::{self, Stuck, places::Place, user_hooks};

/// Which of the yeses given before a script could be approved by itself: its name, and the distro it runs in by its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Which {
    pub distro: Option<String>,
    pub name: String,
}

impl Which {
    pub fn read(said: &str) -> Self {
        let (distro, name) = match said.split_once('/') {
            Some((distro, name)) => (Some(distro.to_owned()), name),
            None => (None, said),
        };
        Self {
            distro,
            name: name.to_owned(),
        }
    }

    pub fn said(&self) -> String {
        match &self.distro {
            Some(distro) => format!("{distro}/{}", self.name),
            None => self.name.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Goes {
    /// With its entries, and the person's own come back.
    Whole,
    /// Only the yes, once nothing calls it.
    Yes,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Stays {
    /// It is not what the person was shown.
    Changed,
    /// These files call it still.
    Called(Vec<String>),
    /// What would call it could not be read or written, or its distro did not answer.
    Unreached,
}

/// One to look over, as its yes was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Earlier {
    pub which: Which,
    pub yes: HookYes,
}

fn ledger_of(data: &Path, distro: Option<&str>) -> Option<Ledger> {
    let machine = agents_sync::here();
    match distro {
        Some(id) => Ledger::of_distro(data, &machine, id),
        None => Ledger::mine(data, &machine),
    }
}

pub(crate) fn found(data: &Path, which: &Which) -> Option<Earlier> {
    let ledger = ledger_of(data, which.distro.as_deref())?;
    let (_, yes) = ledger.hook_named(&which.name)?;
    Some(Earlier {
        which: which.clone(),
        yes: yes.clone(),
    })
}

/// The files that call it now, or none when one of them cannot be read.
pub(crate) fn callers(place: &Place, one: &Earlier) -> Option<Vec<Calls>> {
    let found = hook_calls::calls(place, &one.yes.name, &one.yes.agents);
    // In a distro that stopped meanwhile, a file that is there reads as one that is not.
    found.filter(|_| one.which.distro.is_none() || place.home.is_dir())
}

/// The entries of the person's that come back once it goes whole. In a distro none were taken out.
pub(crate) fn returns(data: &Path, one: &Earlier) -> Vec<(String, String)> {
    if one.which.distro.is_some() {
        return Vec::new();
    }
    let Some(ledger) = ledger_of(data, None) else {
        return Vec::new();
    };
    let Some((file, _)) = ledger.hook_named(&one.which.name) else {
        return Vec::new();
    };
    let from = ledger.brought(file).into_iter().flat_map(|all| &all.from);
    from.filter_map(|from| Some((from.at.clone(), from.taken.clone()?)))
        .collect()
}

/// Where the programs that call it keep their files, or none when its distro is gone. It starts that distro.
pub(crate) fn place_of(which: &Which) -> Result<Option<Place>, Stays> {
    let Some(id) = &which.distro else {
        return wiring::hooks_place(None)
            .map(Some)
            .map_err(|_| Stays::Unreached);
    };
    // Gone from this computer, it took with it all that called it.
    let Some(name) = Current.distro_named(id) else {
        return Ok(None);
    };
    if !wiring::distro_starts(&name) {
        return Err(Stays::Unreached);
    }
    let place = wiring::hooks_place(Some(&name));
    place.map(Some).map_err(|_| Stays::Unreached)
}

// The yes is the last to go: while anything calls it, it stays, so no program is left calling what is not there.
pub(crate) fn withdrawn(
    data: &Path,
    one: &Earlier,
    goes: Goes,
    place: Option<&Place>,
) -> Result<(), Stays> {
    let mut ledger = ledger_of(data, one.which.distro.as_deref()).ok_or(Stays::Unreached)?;
    let file = match ledger.hook_named(&one.which.name) {
        Some((file, yes)) if *yes == one.yes => file.to_owned(),
        _ => return Err(Stays::Changed),
    };
    if let Some(place) = place {
        if goes == Goes::Whole {
            may_go(&ledger, &file, one, place)?;
            whole(data, &mut ledger, &file, one, place)?;
        }
        let left = callers(place, one).ok_or(Stays::Unreached)?;
        if !left.is_empty() {
            return Err(Stays::Called(left.into_iter().map(|one| one.at).collect()));
        }
    }
    ledger.drop_hook(&file);
    ledger.keep(data).map_err(|_| Stays::Unreached)?;
    agents::drop_scripts(&ledger.scripts(data), &one.yes.name);
    Ok(())
}

// Asked before the first write, so one that cannot go whole stays whole, with nothing running twice.
fn may_go(ledger: &Ledger, file: &str, one: &Earlier, place: &Place) -> Result<(), Stays> {
    let (name, agents) = (&one.yes.name, &one.yes.agents);
    let stay = hook_calls::would_stay(place, name, agents).ok_or(Stays::Unreached)?;
    if !stay.is_empty() {
        return Err(Stays::Called(stay));
    }
    match one.which.distro.is_some() || hooks_original::may_return(ledger, file) {
        true => Ok(()),
        false => Err(Stays::Unreached),
    }
}

// All its files or none: one that fails leaves the ones before it, and what is remembered of them, as they were.
fn whole(
    data: &Path,
    ledger: &mut Ledger,
    file: &str,
    one: &Earlier,
    place: &Place,
) -> Result<(), Stays> {
    let calling = callers(place, one).ok_or(Stays::Unreached)?;
    let back = ledger.brought(file).into_iter().flat_map(|all| &all.from);
    let touched = calling
        .into_iter()
        .map(|one| one.at)
        .chain(back.map(|from| from.at.clone()));
    let before = Before::of(touched.map(PathBuf::from)).map_err(|_| Stays::Unreached)?;
    let was = ledger.clone();
    if taken_out(data, ledger, file, one, place).is_ok() {
        return Ok(());
    }
    before.again(place);
    *ledger = was;
    let _ = ledger.keep(data);
    Err(Stays::Unreached)
}

fn taken_out(
    data: &Path,
    ledger: &mut Ledger,
    file: &str,
    one: &Earlier,
    place: &Place,
) -> Result<(), Stuck> {
    if one.which.distro.is_none() {
        let back = hooks_original::settled(Some(place), ledger, file, &[]);
        if back.changed {
            ledger.keep(data).map_err(|_| Stuck::NoSuch)?;
        }
        if let Some(why) = back.stuck {
            return Err(why);
        }
    }
    user_hooks::unregister(place, &one.yes.name, &one.yes.agents)
}

#[cfg(test)]
#[path = "hooks_earlier_test.rs"]
mod tests;
