//! What the person reads before a conversation opens, and what their yes opens.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use serde_json::Value;
use tauri::Manager;
use tisty_plugin::calls::talks::{TalkOpened, TalksOpen};
use tisty_plugin::calls::things::{Outcome, Thing};
use tisty_plugin::calls::{Fault, Refused, read};
use tisty_plugin::record::Installed;
use tisty_talks::agents::FAMILIAR;
use tisty_talks::open::Patience;

use super::about::{self, About};
use super::added::{self, Added, All, Works};
use super::held::{Asked, Rights};
use super::kept::{self, Earlier};
use super::{Talks, judge, places};
use crate::platform::{Current, Lead};
use crate::plugin_bridge::Approved;
use crate::plugin_capture::only;
use crate::{Session, held};

const TOLD_IN: &str = "main";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    agent: String,
    name: String,
    /// The very program that would run, and what it is told as it starts.
    program: String,
    args: Vec<String>,
    /// Where it may write.
    works: Works,
    /// Whether it was seen to ask before it acts, started as it is now.
    asks: bool,
}

/// What the window shows before anything is opened.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Looked {
    ticket: String,
    agents: Vec<Choice>,
    about: Option<About>,
    /// Whether it goes on with one, all of which the plugin will hear.
    again: bool,
}

struct Waiting {
    ticket: String,
    of: Option<Thing>,
    earlier: Option<Earlier>,
    /// Each as they were shown it: its name in the registry, and the print of what would run.
    shown: Vec<(String, String)>,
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

fn allowed(app: &tauri::AppHandle, id: &str) -> Result<Installed, Refused> {
    let record = app.state::<Approved>().record(id).ok_or(Refused::Stopped)?;
    match Rights::of(&record).open {
        true => Ok(record),
        false => Err(Refused::Off),
    }
}

fn look(app: &tauri::AppHandle, id: &str, args: &Value) -> Result<Looked, Fault> {
    let record = allowed(app, id)?;
    let asked: TalksOpen = read(args)?;
    // No place outside Tisty is known here yet.
    if asked.place.0.is_some() {
        return Err(Refused::Missing.into());
    }
    let session = app.state::<Mutex<Session>>();
    let private = held(&session).paths.private();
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
    let all = added::all(&private).map_err(|_| Refused::Failed)?;
    let found = to_open(&all, id, wanted.as_deref())?;
    let told = |of: &Thing| about::told(&held(&session).state, &record, of);
    let (about, of) = now_about(asked.of.0, earlier.as_ref(), told)?.unzip();
    let ticket = ulid::Ulid::generate().to_string();
    let goes_on_in = earlier.as_ref().map(|one| Works::In(one.folder.clone()));
    let looked = Looked {
        ticket: ticket.clone(),
        agents: found
            .iter()
            .map(|(one, program)| Choice {
                agent: one.id.clone(),
                name: one.name.clone(),
                program: program.to_string_lossy().into_owned(),
                args: one.args.clone(),
                works: goes_on_in.clone().unwrap_or_else(|| one.works.clone()),
                asks: one.asks(program),
            })
            .collect(),
        about,
        again: earlier.is_some(),
    };
    let shown = found
        .iter()
        .map(|(one, program)| (one.id.clone(), shown(one, program)));
    let waiting = Waiting {
        ticket,
        of,
        earlier,
        shown: shown.collect(),
    };
    self::waiting().insert(id.to_owned(), waiting);
    Ok(looked)
}

/// Those the plugin may open now of the one it wants, or of any. One gone on with is only for the agent it was with.
fn to_open<'a>(
    all: &'a All,
    plugin: &str,
    wanted: Option<&str>,
) -> Result<Vec<(&'a Added, PathBuf)>, Refused> {
    let named = |one: &&Added| wanted.is_none_or(|wanted| wanted == one.id);
    let found = all.open_to(plugin).filter(named);
    let found: Vec<_> = found
        .filter_map(|one| Some((one, found_program(one)?)))
        .collect();
    match found.is_empty() {
        true => Err(Refused::NotRunning),
        false => Ok(found),
    }
}

fn found_program(one: &Added) -> Option<PathBuf> {
    crate::wiring::talkers::found(&one.command)
}

/// One gone on with is still about what it was, when nothing else is said and the plugin may still read that.
fn now_about(
    now: Option<Thing>,
    earlier: Option<&Earlier>,
    told: impl Fn(&Thing) -> Result<About, Fault>,
) -> Result<Option<(About, Thing)>, Fault> {
    if let Some(of) = now {
        return Ok(Some((told(&of)?, of)));
    }
    let was = earlier.and_then(|one| one.of.clone());
    Ok(was.and_then(|of| Some((told(&of).ok()?, of))))
}

/// All that was read of it before the yes: what runs and where it writes.
fn shown(one: &Added, program: &Path) -> String {
    format!("{} {:?}", one.print(program), one.works)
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
    folder: Option<PathBuf>,
) -> Result<TalkOpened, Fault> {
    only(&window, TOLD_IN).map_err(|_| Refused::Unknown)?;
    tauri::async_runtime::spawn_blocking(move || yes(&app, &id, &ticket, &agent, folder))
        .await
        .map_err(|_| Refused::Failed)?
}

fn yes(
    app: &tauri::AppHandle,
    id: &str,
    ticket: &str,
    agent: &str,
    folder: Option<PathBuf>,
) -> Result<TalkOpened, Fault> {
    // The yes comes later than the call, so it is asked again, in the same place.
    let record = allowed(app, id)?;
    let said = waiting()
        .remove(id)
        .filter(|one| one.ticket == ticket)
        .ok_or(Refused::Missing)?;
    let read = said.shown.iter().find(|(one, _)| one == agent);
    let (_, read) = read.ok_or(Refused::Missing)?;
    let places = {
        let session = app.state::<Mutex<Session>>();
        let now = held(&session);
        if let Some(of) = &said.of {
            about::told(&now.state, &record, of)?;
        }
        places(&now)
    };
    let all = added::all(&places.private).map_err(|_| Refused::Failed)?;
    let one = all.open_to(id).find(|one| one.id == agent);
    let one = one.ok_or(Refused::NotRunning)?;
    let program = found_program(one).ok_or(Refused::NotRunning)?;
    // Their yes was to that program, told that and writing there, and to nothing put in its place since.
    if shown(one, &program) != *read {
        return Err(Refused::Changed.into());
    }
    let folder = match &said.earlier {
        Some(earlier) => goes_on_in(earlier, &places.rooms)?,
        None => writes_in(&one.works, folder)?,
    };
    let asked = Asked {
        plugin: id.to_owned(),
        agent: one.clone(),
        program,
        knows: &FAMILIAR,
        title: said.earlier.as_ref().and_then(|one| one.title.clone()),
        of: said.of,
        earlier: said.earlier,
        folder,
        patience: Patience::default(),
    };
    let lead = |command| Current.led(command);
    let talks = app.state::<Talks>();
    let opened = talks.begin(
        asked,
        &places,
        &lead,
        judge(app, places.private.clone()),
        Box::new(|| {}),
    )?;
    Ok(TalkOpened {
        answer: Outcome::Done,
        talk: Some(opened.id),
    })
}

/// The one it wrote in, if it is still there. Of those only Tisty's own is made again.
fn goes_on_in(earlier: &Earlier, rooms: &Path) -> Result<Option<PathBuf>, Refused> {
    match earlier.folder.starts_with(rooms) {
        true => Ok(None),
        false => writes_in(&Works::In(earlier.folder.clone()), None),
    }
}

/// The folder it writes in, or none for one of its own. One that is not there is said, and never made.
fn writes_in(works: &Works, said: Option<PathBuf>) -> Result<Option<PathBuf>, Refused> {
    let folder = match works {
        Works::Apart => return Ok(None),
        Works::In(folder) => folder.clone(),
        Works::Asks => said.ok_or(Refused::Missing)?,
    };
    match folder.is_absolute() && folder.is_dir() {
        true => Ok(Some(folder)),
        false => Err(Refused::Missing),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_whose_agent_is_gone_is_not_gone_on_with_and_no_other_takes_its_place() {
        let here = std::env::current_exe().unwrap();
        let agent = |id: &str| -> Added {
            let one = serde_json::json!({
                "id": id, "name": id, "command": here, "plugins": ["one"], "on": true,
            });
            serde_json::from_value(one).unwrap()
        };
        let all = |agents: Vec<Added>| All { on: true, agents };
        let ids = |all: &All, wanted: Option<&str>| {
            to_open(all, "one", wanted).map(|found| {
                let ids = found.into_iter().map(|(one, _)| one.id.clone());
                ids.collect::<Vec<_>>()
            })
        };

        let both = all(vec![agent("a"), agent("b")]);
        assert_eq!(ids(&both, Some("a")), Ok(vec!["a".to_owned()]));
        let without = all(vec![agent("b")]);
        assert_eq!(ids(&without, Some("a")), Err(Refused::NotRunning));
        assert_eq!(ids(&without, None), Ok(vec!["b".to_owned()]));
        let mut off = both;
        off.agents[0].on = false;
        assert_eq!(ids(&off, Some("a")), Err(Refused::NotRunning));
    }

    #[test]
    fn it_goes_on_only_where_the_folder_of_the_person_still_is() {
        let room = tempfile::tempdir().unwrap();
        let (rooms, theirs) = (room.path().join("rooms"), room.path().join("site"));
        std::fs::create_dir(&theirs).unwrap();
        let of = |folder: PathBuf| Earlier {
            talk: tisty_plugin::calls::Id(ulid::Ulid::generate()),
            client: "a".to_owned(),
            name: "A".to_owned(),
            session: "one".to_owned(),
            cut: false,
            folder,
            title: None,
            of: None,
            at: String::new(),
        };
        let went = goes_on_in(&of(theirs.clone()), &rooms);
        assert_eq!(went, Ok(Some(theirs.clone())));
        std::fs::remove_dir(&theirs).unwrap();
        let went = goes_on_in(&of(theirs.clone()), &rooms);
        assert_eq!(went, Err(Refused::Missing));
        assert!(!theirs.exists());
        assert_eq!(
            goes_on_in(&of(rooms.join("gone").join("work")), &rooms),
            Ok(None)
        );
    }

    #[test]
    fn it_writes_where_the_person_said_and_nowhere_else() {
        let room = tempfile::tempdir().unwrap();
        let (here, gone) = (room.path().to_path_buf(), room.path().join("gone"));
        let other = Some(std::env::temp_dir());

        assert_eq!(writes_in(&Works::Apart, other.clone()), Ok(None));
        let same = Works::In(here.clone());
        assert_eq!(writes_in(&same, other.clone()), Ok(Some(here.clone())));
        assert_eq!(writes_in(&Works::Asks, None), Err(Refused::Missing));
        let asked = writes_in(&Works::Asks, Some(here.clone()));
        assert_eq!(asked, Ok(Some(here)));
        for lost in [gone, "work".into()] {
            let lost = writes_in(&Works::In(lost), other.clone());
            assert_eq!(lost, Err(Refused::Missing));
        }
    }

    #[test]
    fn one_gone_on_with_is_still_about_what_it_was_when_that_may_be_read() {
        let thing = |id: &str| serde_json::from_value(serde_json::json!({ "folder": id })).unwrap();
        let (was, now): (Thing, Thing) = (
            thing("01MAX005P6GG9NXKKNM7F1943Q"),
            thing("01MB1T494V5J3R4JBG1DDQVZTK"),
        );
        let earlier = serde_json::json!({ "talk": "01MB1T494V5J3R4JBG1DDQVZTK", "client": "a", "name": "A",
            "session": "s", "folder": "f", "title": null, "of": was, "at": "" });
        let earlier: Earlier = serde_json::from_value(earlier).unwrap();

        let reads = |thing: &Thing| match *thing == was || *thing == now {
            true => Ok(About {
                kind: about::Kind::Folder,
                title: "Shop".to_owned(),
            }),
            false => Err(Refused::Missing.into()),
        };
        let nothing = |_: &Thing| Err(Refused::Missing.into());
        let of = |said, earlier, reads: &dyn Fn(&Thing) -> Result<About, Fault>| {
            now_about(said, earlier, reads).map(|one| one.map(|(_, of)| of))
        };
        let earlier = Some(&earlier);
        assert_eq!(of(None, earlier, &reads), Ok(Some(was.clone())));
        assert_eq!(
            of(Some(now.clone()), earlier, &reads),
            Ok(Some(now.clone()))
        );
        assert_eq!(of(None, None, &reads), Ok(None));
        assert_eq!(of(None, earlier, &nothing), Ok(None));
        assert_eq!(
            of(Some(now.clone()), earlier, &nothing).unwrap_err().why,
            Refused::Missing
        );
    }
}
