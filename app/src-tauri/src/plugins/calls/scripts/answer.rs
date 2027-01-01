use std::path::Path;
use std::sync::Mutex;

use serde_json::Value;
use tauri::Manager;
use tisty_core::State;
use tisty_core::api::programs::scripts::{self, Kept, Standing};
use tisty_core::event;
use tisty_plugin::calls::scripts::{
    ProcessesDrop, ProcessesKeep, ProcessesList, ScriptCard, ScriptWhere,
};
use tisty_plugin::calls::things::{Outcome, Settled, Thing};
use tisty_plugin::calls::{Fault, Listed, Refused, json, read};

use crate::plugin_next::Called;
use crate::plugins::asking::files;
use crate::plugins::asking::hanging;
use crate::plugins::asking::scripts::{Near, ask, given};
use crate::plugins::kept::placed::standing::{self, on_this_computer};
use crate::plugins::kept::scripts::{WSL, called as run_by, state_of};
use crate::{Session, held};

pub fn answer(called: &Called<'_>) -> Result<Value, Fault> {
    let session = called.app.state::<Mutex<Session>>();
    if held(&session).behind() {
        let _ = crate::plugins::kept::found::caught_up(&session);
    }
    let paths = held(&session).paths.clone();
    let home = paths.plugins();
    let pass = called.pass;
    match called.door.name {
        "processes.keep" => {
            let near = Near {
                placed: &|id| {
                    let in_distro = || pass.needs(WSL);
                    let private = paths.private();
                    on_this_computer(|here| given(&private, pass.id(), &in_distro, here, id))
                        .ok_or(Refused::Failed)?
                },
                hung: &|of| {
                    let state = &held(&session).state;
                    Ok(hanging(state, hanging::hung(state, pass.whole(), of)?))
                },
                filed: &|of| {
                    let (said, at) = files::script(called, of)?;
                    Ok((said, standing::shown(&at)))
                },
            };
            let scripts = read::<ProcessesKeep>(called.args)?;
            Ok(json(&ask(&home, pass, called.label, scripts, &near)?)?)
        }
        "processes.list" => {
            let one = read::<ProcessesList>(called.args)?.script.0;
            let one = one.as_ref().map(|name| name.as_str());
            let told = |of: &event::Thing| hanging::told(&held(&session).state, pass.whole(), of);
            Ok(json(&Listed::whole(cards(&home, pass.id(), one, &told)?))?)
        }
        "processes.drop" => {
            let one = read::<ProcessesDrop>(called.args)?.script;
            match scripts::dropped(&home, pass.id(), one.as_str()) {
                Ok(true) => Ok(json(&Settled {
                    answer: Outcome::Done,
                    things: Vec::new(),
                    print: None,
                    review: None,
                })?),
                Ok(false) => Err(Refused::Missing.into()),
                Err(_) => Err(Refused::Failed.into()),
            }
        }
        _ => Err(Refused::Unknown.into()),
    }
}

/// What it hangs from as its plugin may name it, or none once it may not.
type Told<'a> = &'a dyn Fn(&event::Thing) -> Option<Thing>;

fn hanging(state: &State, of: event::Thing) -> (event::Thing, String) {
    let named = match &of {
        event::Thing::Task(id) => state.tasks.get(id).map(|task| task.title.clone()),
        event::Thing::Doc(id) | event::Thing::Entry(id, _) => {
            state.docs.get(id).and_then(|doc| doc.title.clone())
        }
        event::Thing::Folder(id) => state.folders.get(id).map(|folder| folder.name.clone()),
        event::Thing::Unknown(_) => None,
    };
    (of, named.unwrap_or_default())
}

pub(crate) fn cards(
    home: &Path,
    owner: &str,
    only: Option<&str>,
    told: Told<'_>,
) -> Result<Vec<ScriptCard>, Refused> {
    let program = crate::command::calling();
    let all: Vec<ScriptCard> = scripts::standing(home, owner)
        .into_iter()
        .filter(|one| only.is_none_or(|name| name == one.name))
        .map(|one| card(home, owner, one, &program, told))
        .collect();
    match only.is_some() && all.is_empty() {
        true => Err(Refused::Missing),
        false => Ok(all),
    }
}

fn card(home: &Path, owner: &str, one: Standing, program: &str, told: Told<'_>) -> ScriptCard {
    let kept = match scripts::kept(home, owner, &one.name) {
        Kept::Here(kept) => Some(kept),
        Kept::Absent | Kept::Unread => None,
    };
    ScriptCard {
        lines: kept
            .as_ref()
            .map(|kept| run_by(kept, program))
            .unwrap_or_default(),
        of: kept
            .as_ref()
            .and_then(|kept| told(kept.manner.of.as_ref()?)),
        place: one.place.map(|place| place.id),
        works: kept.map(|kept| match kept.manner.where_called {
            true => ScriptWhere::Caller,
            false => ScriptWhere::Place,
        }),
        seconds: one.seconds,
        at: one.at.map(|at| at.to_string()),
        state: state_of(one.state),
        script: one.name,
    }
}
