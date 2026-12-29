//! What the person reads before a conversation opens, and what their yes opens.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use serde_json::Value;
use tauri::Manager;
use tisty_plugin::calls::talks::{TalkOpened, TalksOpen};
use tisty_plugin::calls::things::{Outcome, Thing};
use tisty_plugin::calls::{Fault, Refused, read};
use tisty_talks::open::Patience;

use super::held::{Asked, Rights};
use super::kept::{self, Earlier};
use super::{Talks, judge, places};
use crate::platform::{Current, Lead};
use crate::plugin_bridge::Approved;
use crate::plugin_capture::only;
use crate::wiring::talkers::talkers;
use crate::{Session, held};

const TOLD_IN: &str = "main";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    agent: String,
    name: String,
    /// The very program that would run.
    program: String,
    /// Whether Tisty knows how to tell that it asks first.
    asks: bool,
}

/// What the window shows before anything is opened.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Looked {
    ticket: String,
    agents: Vec<Choice>,
    /// Where it may write, when it is no empty folder of Tisty's.
    folder: Option<String>,
    of: Option<Thing>,
    /// Whether it goes on with one, all of which the plugin will hear.
    again: bool,
}

struct Waiting {
    ticket: String,
    of: Option<Thing>,
    earlier: Option<Earlier>,
    /// Each with the very program they were shown.
    agents: Vec<(&'static str, PathBuf)>,
}

// One of each plugin waits at most, and a newer one of its own takes its place.
static WAITING: Mutex<BTreeMap<String, Waiting>> = Mutex::new(BTreeMap::new());

/// The person pressed something of the plugin's and it asks to talk: what they read before they say yes.
#[tauri::command]
pub async fn plugin_talk_look(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
    args: Value,
) -> Result<Looked, Fault> {
    only(&window, TOLD_IN).map_err(|_| Refused::Unknown)?;
    tauri::async_runtime::spawn_blocking(move || look(&app, &id, &args))
        .await
        .map_err(|_| Refused::Failed)?
}

fn allowed(app: &tauri::AppHandle, id: &str) -> Result<(), Refused> {
    let record = app.state::<Approved>().record(id).ok_or(Refused::Stopped)?;
    match Rights::of(&record).open {
        true => Ok(()),
        false => Err(Refused::Off),
    }
}

fn look(app: &tauri::AppHandle, id: &str, args: &Value) -> Result<Looked, Fault> {
    allowed(app, id)?;
    let asked: TalksOpen = read(args)?;
    // No place outside Tisty is known here yet.
    if asked.place.0.is_some() {
        return Err(Refused::Missing.into());
    }
    let private = held(&app.state::<Mutex<Session>>()).paths.private();
    let earlier = match asked.resume.0 {
        None => None,
        Some(Thing::Talk { talk }) => {
            let mut all = kept::earlier(&private, id).into_iter();
            Some(all.find(|one| one.talk == talk).ok_or(Refused::Missing)?)
        }
        Some(_) => return Err(Refused::Absent.into()),
    };
    let wanted = earlier.as_ref().map(|one| one.client.clone());
    let wanted = wanted.or_else(|| asked.agent.0.map(|one| one.as_str().to_owned()));
    let found = talkers().into_iter().filter_map(|one| {
        let named = wanted
            .as_ref()
            .is_none_or(|wanted| wanted == one.way.client);
        let program = one.program.filter(|_| named)?;
        Some((one.way, one.name, program))
    });
    let found: Vec<_> = found.collect();
    if found.is_empty() {
        return Err(Refused::NotRunning.into());
    }
    let ticket = ulid::Ulid::generate().to_string();
    let looked = Looked {
        ticket: ticket.clone(),
        agents: found
            .iter()
            .map(|(way, name, program)| Choice {
                agent: way.client.to_owned(),
                name: name.clone(),
                program: program.to_string_lossy().into_owned(),
                asks: way.asks.is_some(),
            })
            .collect(),
        folder: None,
        of: about(asked.of.0.clone(), earlier.as_ref()),
        again: earlier.is_some(),
    };
    let waiting = Waiting {
        ticket,
        of: asked.of.0,
        earlier,
        agents: found
            .into_iter()
            .map(|(way, _, program)| (way.client, program))
            .collect(),
    };
    self::waiting().insert(id.to_owned(), waiting);
    Ok(looked)
}

fn waiting() -> std::sync::MutexGuard<'static, BTreeMap<String, Waiting>> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The person said yes to what that ticket showed them, with the agent they chose of those it named.
#[tauri::command]
pub async fn plugin_talk_yes(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
    ticket: String,
    agent: String,
) -> Result<TalkOpened, Fault> {
    only(&window, TOLD_IN).map_err(|_| Refused::Unknown)?;
    tauri::async_runtime::spawn_blocking(move || yes(&app, &id, &ticket, &agent))
        .await
        .map_err(|_| Refused::Failed)?
}

/// One gone on with is still about what it was, when nothing else is said.
fn about(now: Option<Thing>, earlier: Option<&Earlier>) -> Option<Thing> {
    now.or_else(|| earlier?.of.clone())
}

fn yes(app: &tauri::AppHandle, id: &str, ticket: &str, agent: &str) -> Result<TalkOpened, Fault> {
    // The yes comes later than the call, so it is asked again, in the same place.
    allowed(app, id)?;
    let shown = waiting()
        .remove(id)
        .filter(|one| one.ticket == ticket)
        .ok_or(Refused::Missing)?;
    let mut programs = shown.agents.into_iter();
    let program = programs.find(|(client, _)| *client == agent);
    let (_, program) = program.ok_or(Refused::Missing)?;
    let mut found = talkers().into_iter();
    let one = found.find(|one| one.way.client == agent);
    let one = one.ok_or(Refused::NotRunning)?;
    // Their yes was to that program and to no other found since under its name.
    if one.program.as_ref() != Some(&program) {
        return Err(Refused::Changed.into());
    }
    let places = places(&held(&app.state::<Mutex<Session>>()));
    let asked = Asked {
        plugin: id.to_owned(),
        way: one.way,
        program,
        name: one.name,
        title: shown.earlier.as_ref().and_then(|one| one.title.clone()),
        of: about(shown.of, shown.earlier.as_ref()),
        earlier: shown.earlier,
        folder: None,
        patience: Patience::default(),
    };
    let lead = |command| Current.led(command);
    let talks = app.state::<Talks>();
    let opened = talks.begin(asked, &places, &lead, judge(app), Box::new(|| {}))?;
    Ok(TalkOpened {
        answer: Outcome::Done,
        talk: Some(opened.id),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_gone_on_with_is_still_about_what_it_was() {
        let thing = |id: &str| serde_json::from_value(serde_json::json!({ "folder": id })).unwrap();
        let (was, now): (Thing, Thing) = (
            thing("01MAX005P6GG9NXKKNM7F1943Q"),
            thing("01MB1T494V5J3R4JBG1DDQVZTK"),
        );
        let earlier = serde_json::json!({ "talk": "01MB1T494V5J3R4JBG1DDQVZTK", "client": "a", "name": "A",
            "session": "s", "folder": "f", "title": null, "of": was, "at": "" });
        let earlier: Earlier = serde_json::from_value(earlier).unwrap();

        assert_eq!(about(None, Some(&earlier)), Some(was));
        assert_eq!(about(Some(now.clone()), Some(&earlier)), Some(now));
        assert_eq!(about(None, None), None);
    }
}
