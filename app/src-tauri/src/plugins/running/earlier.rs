//! The scripts approved before each kept which plugin asked for it. They are the person's to take back, in Settings.

use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use tisty_core::Paths;
use tisty_core::api::programs::scripts;
use tisty_core::api::syncing::agents::hooks_went::HooksWent;
use tisty_plugin::calls::scripts::ScriptState;

use crate::answers::agents_sync;
use crate::answers::hooks_earlier::{self as hooks, Earlier, Stays, Which};
use crate::plugins::kept::from_window::only;
use crate::plugins::kept::scripts::state_of;
use crate::wiring::hook_calls::Calls;
use crate::wiring::{self, places::Place};
use crate::{Answer, Refusal, Session, held};

const TOLD_IN: &str = "main";

/// The one the person is reading before they say yes. A newer one takes its place.
static ASKING: Mutex<Option<Question>> = Mutex::new(None);

fn asking() -> MutexGuard<'static, Option<Question>> {
    ASKING.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Clone)]
struct Question {
    ticket: String,
    one: Earlier,
    was: Shown,
}

/// One of them in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Seen {
    /// What names it: two of the same name, one in a distro, have each their own.
    earlier: String,
    name: String,
    distro: Option<String>,
    programs: Vec<String>,
    state: ScriptState,
}

/// One as the person reads it before they say yes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    name: String,
    distro: Option<String>,
    /// That distro is no longer on this computer, so only the approval is left.
    gone: bool,
    programs: Vec<String>,
    /// The files of this computer that call it now. Nobody looks in a distro only to ask.
    files: Vec<Calls>,
    /// What the person had there before, which comes back.
    returns: Vec<Returned>,
    /// One of those files cannot be read.
    unread: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Returned {
    at: String,
    raw: String,
}

#[derive(Debug, Serialize)]
pub struct Sheet {
    ticket: String,
    script: Shown,
}

// One that went over to the scripts of its plugin is told there.
fn every(paths: &Paths) -> Vec<(Which, scripts::Earlier)> {
    let (data, here) = (paths.data(), agents_sync::here());
    let over = HooksWent::told_twice(data, &here, &paths.plugins());
    scripts::earlier(data, &here)
        .into_iter()
        .filter(|one| one.distro_id.is_some() || !over.contains(&one.standing.name))
        .map(|one| {
            let which = Which {
                distro: one.distro_id.clone(),
                name: one.standing.name.clone(),
            };
            (which, one)
        })
        .collect()
}

fn programs(one: &scripts::Earlier) -> Vec<String> {
    let named = |id: &String| wiring::hook_agent_named(id).unwrap_or_else(|| id.clone());
    one.callers.iter().map(named).collect()
}

fn seen(paths: &Paths) -> Vec<Seen> {
    every(paths)
        .into_iter()
        .map(|(which, one)| Seen {
            earlier: which.said(),
            programs: programs(&one),
            name: one.standing.name,
            distro: one.standing.distro,
            state: state_of(one.standing.state),
        })
        .collect()
}

fn shown(paths: &Paths, which: &Which, here: Option<&Place>) -> Option<(Earlier, Shown)> {
    let (_, one) = every(paths).into_iter().find(|(known, _)| known == which)?;
    let earlier = hooks::found(paths.data(), which)?;
    let files = match which.distro {
        Some(_) => Some(Vec::new()),
        None => here.and_then(|place| hooks::callers(place, &earlier)),
    };
    let shown = Shown {
        name: which.name.clone(),
        distro: one.standing.distro.clone(),
        gone: one.standing.state == scripts::State::DistroGone,
        programs: programs(&one),
        unread: files.is_none(),
        files: files.unwrap_or_default(),
        returns: hooks::returns(paths.data(), &earlier)
            .into_iter()
            .map(|(at, raw)| Returned { at, raw })
            .collect(),
    };
    Some((earlier, shown))
}

fn question(paths: &Paths, which: &Which, here: Option<&Place>) -> Option<Question> {
    let (one, was) = shown(paths, which, here)?;
    Some(Question {
        ticket: ulid::Ulid::generate().to_string(),
        one,
        was,
    })
}

#[tauri::command(async)]
pub fn plugin_earlier(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<Vec<Seen>> {
    only(&window, TOLD_IN)?;
    let paths = held(&session).paths.clone();
    Ok(seen(&paths))
}

#[tauri::command(async)]
pub fn plugin_earlier_look(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    earlier: String,
) -> Answer<Sheet> {
    only(&window, TOLD_IN)?;
    let paths = held(&session).paths.clone();
    let here = wiring::hooks_place(None).ok();
    let question = question(&paths, &Which::read(&earlier), here.as_ref())
        .ok_or_else(|| Refusal::of("earlierChanged"))?;
    let sheet = Sheet {
        ticket: question.ticket.clone(),
        script: question.was.clone(),
    };
    *asking() = Some(question);
    Ok(sheet)
}

/// The person's yes, only while it is as they were shown. What comes back is what still calls it, and keeps it approved.
#[tauri::command(async)]
pub fn plugin_earlier_yes(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    ticket: String,
) -> Answer<Vec<String>> {
    only(&window, TOLD_IN)?;
    let _asked = crate::UNFINISHED.after();
    let question = taken(&ticket).ok_or_else(|| Refusal::of("stopped"))?;
    // Before the session is held: a distro may take long to start.
    let place = hooks::place_of(&question.one.which);
    let session = held(&session);
    done(&session.paths, &question, place)
}

// Answered once, whatever comes of it.
fn taken(ticket: &str) -> Option<Question> {
    asking().take_if(|one| one.ticket == ticket)
}

fn done(
    paths: &Paths,
    question: &Question,
    place: Result<Option<Place>, Stays>,
) -> Answer<Vec<String>> {
    let Question { one, was, .. } = question;
    let here = place.as_ref().ok().and_then(Option::as_ref);
    if !shown(paths, &one.which, here).is_some_and(|(now, seen)| now == *one && seen == *was) {
        return Err(Refusal::of("earlierChanged"));
    }
    Ok(
        match place.and_then(|place| hooks::withdrawn(paths.data(), one, place.as_ref())) {
            Ok(()) => Vec::new(),
            Err(Stays::Called(files)) => files,
            Err(Stays::Changed | Stays::Unreached) => vec![match &was.distro {
                Some(distro) => format!("{} · {distro}", was.name),
                None => was.name.clone(),
            }],
        },
    )
}

#[cfg(test)]
#[path = "earlier_test.rs"]
mod tests;
