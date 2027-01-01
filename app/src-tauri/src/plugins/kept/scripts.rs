//! What every hand on the approved scripts of a plugin shares: how one is told, where it stands and who hears of a change.

use std::path::Path;
use std::sync::Mutex;

use tauri::Manager;
use tisty_core::api::mcp::agent::secret_in;
use tisty_core::api::programs::scripts::{
    self, Approval, Distro, Kept, Place, State as Stands, Wanted,
};
use tisty_core::api::syncing::agents::{Ledger, extension, hook_run};
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::scripts::{ScriptCall, ScriptCalls, ScriptState, ScriptWritten};
use tisty_plugin::placed::{Placed, Places};
use tisty_plugin::watching::PROCESSES;

use super::placed::{self, standing};
use crate::plugins::kept::mirrors::waking::{self, Wake};
use crate::plugins::kept::watches;
use crate::{Answer, Refusal, Session, held};

pub const KEEP: &str = "processes.keep";
pub const WSL: &str = "platform.wsl";

// By the folder itself and never by how it is written: a link may lead elsewhere since, and one folder has many names.
pub fn still_given(all: &Places, place: &Place, distro: Option<&Distro>) -> bool {
    let is = |one: &Placed| match (distro, &one.distro) {
        (None, None) => standing::same(place.real(), &one.real),
        (Some(its), Some(given)) => {
            Ledger::distro_key(&given.id).as_ref() == Some(&its.id)
                && place.is_reached_at(&one.real)
        }
        _ => false,
    };
    all.get(&place.id).is_some_and(is)
}

/// Every change to what `processes.list` answers that no call of its plugin made goes through here: that plugin alone is
/// told, also when it failed, for it may have written a part.
pub fn changed<T>(tells: &dyn Fn(&str), id: &str, change: impl FnOnce() -> Answer<T>) -> Answer<T> {
    let done = change();
    tells(id);
    done
}

pub fn tells(app: &tauri::AppHandle) -> impl Fn(&str) + '_ {
    |id| {
        watches::moved(app, PROCESSES, Some(id));
        // A mirror may name one, and goes or waits by the yes it has.
        waking::wake(app, Wake::Look);
    }
}

/// The person gave a folder to this plugin or took one back: what ran in one that is not its any more stops.
pub fn places_changed(app: &tauri::AppHandle, id: &str) -> Answer<()> {
    let paths = held(&app.state::<Mutex<Session>>()).paths.clone();
    changed(&tells(app), id, || {
        left_without(&paths.plugins(), &paths.private(), id)
    })
}

// Places that cannot be read now say nothing of what the person took back.
pub fn left_without(home: &Path, private: &Path, id: &str) -> Answer<()> {
    let Ok(all) = placed::lasting(private, id) else {
        return Ok(());
    };
    let given = |place: &Place, distro: Option<&Distro>| still_given(&all, place, distro);
    scripts::places_left(home, id, &given).map_err(|_| Refusal::of("unwritable"))
}

pub fn known_secret(said: &str) -> bool {
    secret_in(said.as_bytes()).is_some()
}

pub fn runs_with(one: &Wanted) -> Result<String, Refused> {
    let ending = extension(&one.name).ok_or(Refused::Unfit)?;
    if one.distro.is_some() {
        let inside = hook_run::linux_interpreter(ending).ok_or(Refused::Unfit)?;
        return Ok(inside.0.to_owned());
    }
    let runner = scripts::Runner::of(&one.name, None).ok_or(Refused::Unfit)?;
    Ok(plain(&runner.program))
}

pub fn plain(at: &Path) -> String {
    at.components()
        .collect::<std::path::PathBuf>()
        .to_string_lossy()
        .into_owned()
}

// A folder of a distro is written as Linux does, on Windows too.
pub fn told_at(place: &Place) -> String {
    match place.is_in_a_distro() {
        true => place.at.to_string_lossy().into_owned(),
        false => plain(&place.at),
    }
}

// Told only when it is not where the person was told it is.
pub fn leads(place: &Place) -> Option<String> {
    let (real, at) = (standing::shown(place.real()), standing::shown(&place.at));
    (!standing::same(Path::new(&real), Path::new(&at))).then_some(real)
}

pub fn calls(home: &Path, owner: &str, names: &[String]) -> Vec<ScriptCalls> {
    let program = crate::command::calling();
    names
        .iter()
        .filter_map(|name| match scripts::kept(home, owner, name) {
            Kept::Here(one) => Some(ScriptCalls {
                script: name.clone(),
                lines: called(&one, &program),
            }),
            Kept::Absent | Kept::Unread => None,
        })
        .collect()
}

pub fn called(one: &Approval, program: &str) -> Vec<ScriptCall> {
    let named = one.manner.lines.iter().map(|line| Some(line.name.clone()));
    let named: Vec<Option<String>> = match one.manner.lines.is_empty() {
        true => vec![None],
        false => named.collect(),
    };
    let call = |(line, key): (Option<String>, String)| {
        let written = scripts::written_for_shells(program, &key);
        ScriptCall {
            line,
            program: program.to_owned(),
            args: vec![scripts::RUNS.to_owned(), "--name".to_owned(), key],
            written: ScriptWritten {
                cmd: written.cmd,
                powershell: written.powershell,
                sh: written.sh,
            },
        }
    };
    named.into_iter().zip(one.keys()).map(call).collect()
}

pub fn state_of(one: Stands) -> ScriptState {
    match one {
        Stands::Runs => ScriptState::Ready,
        Stands::Paused => ScriptState::Paused,
        Stands::Away => ScriptState::Away,
        Stands::PlaceTaken | Stands::PlaceGone => ScriptState::PlaceMissing,
        Stands::DistroGone => ScriptState::DistroMissing,
        Stands::Changed => ScriptState::Changed,
        Stands::NoInterpreter => ScriptState::NoProgram,
        Stands::Unread => ScriptState::Unreadable,
    }
}
