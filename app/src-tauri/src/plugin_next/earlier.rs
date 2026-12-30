use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use serde_json::Value;
use tauri::Manager;
use tisty_core::api::documents::attach::printed;
use tisty_core::api::programs::scripts;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::scripts::{
    EarlierEnd, EarlierScript, ProcessesDropEarlier, ProcessesListEarlier,
};
use tisty_plugin::calls::{Fault, Listed, Refused, read};
use tisty_plugin::record::Installed;

use super::{Asked, scripts::state_of};
use crate::answers::agents_sync;
use crate::answers::hooks_earlier::{self as hooks, Earlier, Goes, Stays, Which};
use crate::plugin_bridge::{Approved, json, lacks};
use crate::wiring::hook_calls::Calls;
use crate::wiring::{self, places::Place};
use crate::{Answer, Refusal, Session, held};

const KEEP: &str = "processes.keep";
const WSL: &str = "platform.wsl";

/// What the person is being asked, by plugin. A newer question of its own takes the place of the one before.
static ASKING: Mutex<BTreeMap<String, Question>> = Mutex::new(BTreeMap::new());

fn asking() -> MutexGuard<'static, BTreeMap<String, Question>> {
    ASKING.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Clone)]
struct Question {
    ticket: String,
    print: String,
    window: String,
    replaced: bool,
    all: Vec<(Earlier, Shown)>,
}

/// One of them as the person reads it before they say yes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    earlier: String,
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
    /// The same for the same question, so the window knows one the person already said no to.
    print: String,
    replaced: bool,
    scripts: Vec<Shown>,
}

/// What the yes did, and what is left of it: the files that call one still, or its name when Tisty could not get to it.
#[derive(Debug, Serialize)]
pub struct Done {
    items: Vec<EarlierEnd>,
    left: Vec<String>,
}

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    let session = asked.app.state::<Mutex<Session>>();
    let data = held(&session).paths.data().to_path_buf();
    match asked.door.name {
        "processes.listEarlier" => {
            read::<ProcessesListEarlier>(asked.args)?;
            let all = cards(&data, holds(asked.record, WSL));
            Ok(json(&Listed::whole(all))?)
        }
        "processes.dropEarlier" => {
            let wanted = read::<ProcessesDropEarlier>(asked.args)?;
            let here = wiring::hooks_place(None).ok();
            let (question, sheet) =
                question(&data, (asked.record, asked.label), wanted, here.as_ref())?;
            asking().insert(asked.record.id.clone(), question);
            Ok(json(&sheet)?)
        }
        _ => Err(Refused::Unknown.into()),
    }
}

fn every(data: &Path) -> Vec<(Which, scripts::Earlier)> {
    scripts::earlier(data, &agents_sync::here())
        .into_iter()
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

fn cards(data: &Path, distros: bool) -> Vec<EarlierScript> {
    every(data)
        .into_iter()
        .filter(|(which, _)| distros || which.distro.is_none())
        .map(|(which, one)| EarlierScript {
            earlier: which.said(),
            programs: programs(&one),
            script: one.standing.name,
            distro: one.standing.distro,
            seconds: one.standing.seconds,
            state: state_of(one.standing.state),
        })
        .collect()
}

fn shown(
    data: &Path,
    (which, one): (Which, &scripts::Earlier),
    replaced: bool,
    here: Option<&Place>,
) -> Option<(Earlier, Shown)> {
    let earlier = hooks::found(data, &which)?;
    let files = match which.distro {
        Some(_) => Some(Vec::new()),
        None => here.and_then(|place| hooks::callers(place, &earlier)),
    };
    let returns = match replaced {
        true => Vec::new(),
        false => hooks::returns(data, &earlier),
    };
    let shown = Shown {
        earlier: which.said(),
        name: which.name,
        distro: one.standing.distro.clone(),
        gone: one.standing.state == scripts::State::DistroGone,
        programs: programs(one),
        unread: files.is_none(),
        files: files.unwrap_or_default(),
        returns: returns
            .into_iter()
            .map(|(at, raw)| Returned { at, raw })
            .collect(),
    };
    Some((earlier, shown))
}

fn question(
    data: &Path,
    (record, window): (&Installed, &str),
    asked: ProcessesDropEarlier,
    here: Option<&Place>,
) -> Result<(Question, Sheet), Fault> {
    let replaced = asked.replaced;
    let named: Vec<Which> = asked
        .scripts
        .into_iter()
        .map(|one| Which::read(one.as_str()))
        .collect();
    let apart: BTreeSet<String> = named.iter().map(Which::said).collect();
    if named.is_empty() || apart.len() != named.len() {
        return Err(Fault::invalid("scripts"));
    }
    if named.iter().any(|one| one.distro.is_some()) && !holds(record, WSL) {
        return Err(lacks::of(record, WSL).into());
    }
    let there = every(data);
    let all = named
        .into_iter()
        .map(|which| {
            let (_, one) = there.iter().find(|(known, _)| *known == which)?;
            shown(data, (which, one), replaced, here)
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(Refused::Missing)?;
    let called = |one: &Shown| one.unread || !one.files.is_empty();
    if replaced && all.iter().any(|(_, one)| called(one)) {
        return Err(Refused::Unfit.into());
    }
    let ticket = ulid::Ulid::generate().to_string();
    let scripts: Vec<Shown> = all.iter().map(|(_, one)| one.clone()).collect();
    let yeses: Vec<_> = all.iter().map(|(one, _)| &one.yes).collect();
    let same = json(&(replaced, &scripts, yeses))?.to_string();
    let sheet = Sheet {
        ticket: ticket.clone(),
        print: printed(same.as_bytes()),
        replaced,
        scripts,
    };
    let question = Question {
        ticket,
        print: record.print.clone(),
        window: window.to_owned(),
        replaced,
        all,
    };
    Ok((question, sheet))
}

/// The person's yes: only to those the question showed, and only while they are as it showed them.
#[tauri::command(async)]
pub fn plugin_earlier_yes(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
    ticket: String,
) -> Answer<Done> {
    // From the yes on, leaving waits for it.
    let _asked = crate::UNFINISHED.after();
    let question = taken(approved.record(&id), (&id, &ticket, window.label()))?;
    // Before the session is held: a distro may take long to start.
    let places: Vec<_> = question
        .all
        .iter()
        .map(|(one, _)| hooks::place_of(&one.which))
        .collect();
    let session = held(&session);
    done(session.paths.data(), &question, places)
}

// A question is answered once, whatever comes of it.
fn taken(now: Option<Installed>, (id, ticket, window): (&str, &str, &str)) -> Answer<Question> {
    let mut asking = asking();
    let fits = asking
        .get(id)
        .is_some_and(|one| one.ticket == ticket && one.window == window);
    let question = match fits {
        true => asking.remove(id),
        false => None,
    };
    question
        .filter(|one| {
            let distros = one.all.iter().any(|(one, _)| one.which.distro.is_some());
            now.is_some_and(|record| {
                record.print == one.print
                    && holds(&record, KEEP)
                    && (!distros || holds(&record, WSL))
            })
        })
        .ok_or_else(|| Refusal::of("stopped"))
}

fn done(
    data: &Path,
    question: &Question,
    places: Vec<Result<Option<Place>, Stays>>,
) -> Answer<Done> {
    let there = every(data);
    let stands = |(one, was): &(Earlier, Shown), place: &Result<Option<Place>, Stays>| {
        let here = place.as_ref().ok().and_then(Option::as_ref);
        let now = there
            .iter()
            .find(|(which, _)| *which == one.which)
            .and_then(|(which, now)| shown(data, (which.clone(), now), question.replaced, here));
        now.is_some_and(|(now, seen)| now == *one && seen == *was)
    };
    if !question
        .all
        .iter()
        .zip(&places)
        .all(|(one, place)| stands(one, place))
    {
        return Err(Refusal::of("earlierChanged"));
    }
    let goes = match question.replaced {
        true => Goes::Yes,
        false => Goes::Whole,
    };
    let mut left = Vec::new();
    let mut items = Vec::new();
    for ((one, shown), place) in question.all.iter().zip(places) {
        let ended = place.and_then(|place| hooks::withdrawn(data, one, goes, place.as_ref()));
        items.push(EarlierEnd {
            earlier: shown.earlier.clone(),
            dropped: ended.is_ok(),
        });
        match ended {
            Ok(()) => {}
            Err(Stays::Called(files)) => left.extend(files),
            Err(Stays::Changed | Stays::Unreached) => left.push(match &shown.distro {
                Some(distro) => format!("{} · {distro}", shown.name),
                None => shown.name.clone(),
            }),
        }
    }
    Ok(Done { items, left })
}

#[cfg(test)]
#[path = "earlier_test.rs"]
mod tests;
