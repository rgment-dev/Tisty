use std::sync::{Arc, Mutex};

use serde_json::Value;
use tauri::Manager;
use tisty_plugin::calls::files::{FileRead, FilesRead, PlacesAsk, PlacesList};
use tisty_plugin::calls::{Fault, Refused, json, read};

use super::{adding, aside, listing};
use crate::plugins::asking;
use crate::plugins::asking::called::Called;
use crate::plugins::asking::files::{Goes, Opened, count, opened};
use crate::plugins::kept::mirrors::here::names;
use crate::plugins::kept::placed;
use crate::{Session, held};

pub fn answer(asked: &Called<'_>) -> Result<Value, Fault> {
    match asked.door.name {
        // What the person is shown: the window asks them with it, and the plugin is told only what they chose.
        "places.ask" => {
            let args = read::<PlacesAsk>(asked.args)?;
            let session = asked.app.state::<Mutex<Session>>();
            let state = Arc::clone(&held(&session).state);
            let mirrored = |place: &str| names(&state, asked.pass, place);
            Ok(json(&asking::placed::ask(
                asked.app,
                asked.label,
                asked.pass,
                args,
                &mirrored,
            )?)?)
        }
        "places.list" => {
            read::<PlacesList>(asked.args)?;
            Ok(json(&placed::list(
                asked.app,
                asked.label,
                asked.pass.id(),
            )?)?)
        }
        "files.list" => listing::list(asked),
        "files.read" => read_one(asked),
        "files.setAside" | "files.putBack" | "files.forgetAside" | "files.listAside" => {
            aside::answer(asked)
        }
        "files.add" => adding::add(asked),
        _ => Err(Refused::Unknown.into()),
    }
}

fn read_one(asked: &Called<'_>) -> Result<Value, Fault> {
    let args = read::<FilesRead>(asked.args)?;
    let Opened { given, print, .. } = opened(asked, &args, Goes::ToThePlugin)?;
    Ok(json(&FileRead {
        of: args.of,
        content: given.content,
        print,
        veiled: count(given.veiled),
        unchecked: given.unchecked,
        next: given.next,
    })?)
}
