//! What the person does with their agents in Settings, and nobody else: no plugin and no agent reaches any of it.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use tauri::Manager;
use tisty_plugin::calls::{Fault, Refused, plain};

use super::{Seen, places};
use crate::platform::{Current, Lead};
use crate::plugins::kept::from_window::only;
use crate::plugins::kept::talks::added::{self, Added, Limits, Tried, Works};
use crate::wiring::talkers::found;
use crate::{Session, held};

const TOLD_IN: &str = "main";
const ADDED_AT_MOST: usize = 20;
const LONGEST_NAME: usize = 60;
const LONGEST_COMMAND: usize = 1_000;
const ARGS_AT_MOST: usize = 50;
const TRIES_AT_MOST: usize = 20;

/// What was seen of those tried and not kept yet, so what the person keeps is what they saw.
#[derive(Default)]
pub struct Tries(Mutex<Vec<Tried>>);

/// One of theirs as the window draws it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    id: String,
    #[serde(flatten)]
    said: Said,
    /// The file that would run now, or none when there is none by that name.
    program: Option<String>,
    /// Whether it asks first, or nobody knows because it was not tried as it is now.
    asks: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Agents {
    /// Whether any can be opened on this version of the system.
    here: bool,
    on: bool,
    agents: Vec<Shown>,
}

/// What the person writes of one.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Said {
    name: String,
    command: String,
    args: Vec<String>,
    works: Works,
    limits: Limits,
    plugins: std::collections::BTreeSet<String>,
    on: bool,
}

/// What was seen of one as it was started for a moment.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Told {
    program: String,
    /// What it calls itself.
    name: Option<String>,
    /// How it stands: whether it started, and whether the person is in.
    word: &'static str,
    asks: bool,
    images: bool,
    resumes: bool,
}

impl Said {
    fn read(mut self) -> Result<Self, Fault> {
        self.name = self.name.trim().to_owned();
        self.command = self.command.trim().to_owned();
        self.args.retain(|one| !one.trim().is_empty());
        let line = |said: &str| plain(said) && !said.contains(['\n', '\t']);
        let long = |said: &str, most| said.is_empty() || said.chars().count() > most;
        if long(&self.name, LONGEST_NAME) || !line(&self.name) {
            return Err(Fault::invalid("name"));
        }
        if long(&self.command, LONGEST_COMMAND) || !line(&self.command) {
            return Err(Fault::invalid("command"));
        }
        let wrong = |one: &String| long(one, LONGEST_COMMAND) || !line(one);
        if self.args.len() > ARGS_AT_MOST || self.args.iter().any(wrong) {
            return Err(Fault::invalid("args"));
        }
        if matches!(&self.works, Works::In(folder) if !folder.is_absolute() || !folder.is_dir()) {
            return Err(Fault::invalid("works"));
        }
        let Limits {
            rests,
            answers,
            alone,
        } = self.limits;
        let fits = (1..=1_440).contains(&rests) && (1..=240).contains(&answers) && alone <= 1_000;
        match fits {
            true => Ok(self),
            false => Err(Fault::invalid("limits")),
        }
    }

    fn kept(self, id: String, tried: Option<Tried>) -> Added {
        Added {
            id,
            name: self.name,
            command: self.command,
            args: self.args,
            works: self.works,
            limits: self.limits,
            plugins: self.plugins,
            on: self.on,
            tried,
        }
    }
}

fn shown(one: Added) -> Shown {
    let program = found(&one.command);
    let tried = program.as_ref().zip(one.tried.as_ref());
    let tried = tried.filter(|(program, tried)| tried.print == one.print(program));
    Shown {
        asks: tried.map(|(_, tried)| tried.asks),
        program: program.map(|at| at.to_string_lossy().into_owned()),
        id: one.id,
        said: Said {
            name: one.name,
            command: one.command,
            args: one.args,
            works: one.works,
            limits: one.limits,
            plugins: one.plugins,
            on: one.on,
        },
    }
}

/// Off the thread that draws, and only for the window of Tisty.
async fn told<T: Send + 'static>(
    window: &tauri::WebviewWindow,
    app: tauri::AppHandle,
    work: impl FnOnce(&tauri::AppHandle) -> Result<T, Fault> + Send + 'static,
) -> Result<T, Fault> {
    only(window, TOLD_IN).map_err(|_| Refused::Unknown)?;
    tauri::async_runtime::spawn_blocking(move || work(&app))
        .await
        .map_err(|_| Refused::Failed)?
}

fn private(app: &tauri::AppHandle) -> PathBuf {
    places(&held(&app.state::<Mutex<Session>>())).private
}

#[tauri::command]
pub async fn talk_agents(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
) -> Result<Agents, Fault> {
    told(&window, app, |app| {
        let all = added::all(&private(app)).map_err(|_| Refused::Unreadable)?;
        Ok(Agents {
            here: Current.leads(),
            on: all.on,
            agents: all.agents.into_iter().map(shown).collect(),
        })
    })
    .await
}

#[tauri::command]
pub async fn talk_agents_on(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    on: bool,
) -> Result<(), Fault> {
    told(&window, app, move |app| {
        added::change(&private(app), |all| all.on = on).map_err(|_| Refused::Failed.into())
    })
    .await
}

#[tauri::command]
pub async fn talk_agent_keep(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: Option<String>,
    said: Said,
) -> Result<Shown, Fault> {
    told(&window, app, move |app| {
        keep(&private(app), &app.state::<Tries>(), id, said)
    })
    .await
}

fn keep(
    private: &std::path::Path,
    tries: &Tries,
    id: Option<String>,
    said: Said,
) -> Result<Shown, Fault> {
    let said = said.read()?;
    let print = found(&said.command).map(|at| added::print(&said.command, &said.args, &at));
    let tries = tries.0.lock().unwrap_or_else(PoisonError::into_inner);
    let seen = tries
        .iter()
        .rev()
        .find(|one| Some(&one.print) == print.as_ref());
    let seen = seen.cloned();
    drop(tries);
    let kept = added::change(private, |all| {
        let Some(id) = id else {
            if all.agents.len() >= ADDED_AT_MOST {
                return Err(Refused::Full);
            }
            let one = said.kept(ulid::Ulid::generate().to_string(), seen);
            all.agents.push(one.clone());
            return Ok(one);
        };
        let one = all.agents.iter_mut().find(|one| one.id == id);
        let one = one.ok_or(Refused::Missing)?;
        // What was seen before stays written: it is worth nothing for another command, and is there if they put it back.
        *one = said.kept(id, seen.or_else(|| one.tried.take()));
        Ok(one.clone())
    });
    Ok(shown(kept.map_err(|_| Refused::Failed)??))
}

/// Its switch alone, which moves whatever is wrong with the rest of it.
#[tauri::command]
pub async fn talk_agent_on(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
    on: bool,
) -> Result<(), Fault> {
    told(&window, app, move |app| turned(&private(app), &id, on)).await
}

fn turned(private: &std::path::Path, id: &str, on: bool) -> Result<(), Fault> {
    let turned = added::change(private, |all| {
        let one = all.agents.iter_mut().find(|one| one.id == id);
        one.map(|one| one.on = on)
    });
    turned
        .map_err(|_| Refused::Failed)?
        .ok_or_else(|| Refused::Missing.into())
}

#[tauri::command]
pub async fn talk_agent_remove(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
) -> Result<(), Fault> {
    told(&window, app, move |app| {
        added::change(&private(app), |all| all.agents.retain(|one| one.id != id))
            .map_err(|_| Refused::Failed.into())
    })
    .await
}

/// Starts it, hears who it is and ends it, all without a message. What was seen is kept for when the person keeps it.
#[tauri::command]
pub async fn talk_agent_try(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    said: Said,
) -> Result<Told, Fault> {
    told(&window, app, move |app| {
        let rooms = places(&held(&app.state::<Mutex<Session>>())).rooms;
        tried(&rooms, &app.state::<Tries>(), said)
    })
    .await
}

fn tried(rooms: &std::path::Path, tries: &Tries, said: Said) -> Result<Told, Fault> {
    let said = said.read()?;
    let program = found(&said.command).ok_or(Refused::Missing)?;
    let room = rooms.join(format!("try-{}", ulid::Ulid::generate()));
    std::fs::create_dir_all(&room).map_err(|_| Refused::Failed)?;
    let seen = Seen::of(program.clone(), &said.args, &room, &|| false);
    let _ = std::fs::remove_dir_all(&room);
    let seen = seen.ok_or(Refused::NotRunning)?;
    let (_, word) = seen.stands();
    let mut tries = tries.0.lock().unwrap_or_else(PoisonError::into_inner);
    let print = added::print(&said.command, &said.args, &program);
    tries.retain(|one| one.print != print);
    if tries.len() >= TRIES_AT_MOST {
        tries.remove(0);
    }
    // One that did not get to say who it is was not seen to do anything.
    if word != "not-started" {
        tries.push(Tried {
            print,
            asks: seen.asks,
        });
    }
    Ok(Told {
        program: program.to_string_lossy().into_owned(),
        name: seen.name,
        word,
        asks: seen.asks,
        images: seen.images,
        resumes: seen.resumes,
    })
}

#[cfg(test)]
#[path = "settling_test.rs"]
mod tests;
