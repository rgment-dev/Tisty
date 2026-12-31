use std::sync::{Arc, Mutex};

use serde_json::Value;
use tauri::Manager;
use tisty_plugin::calls::files::{PlacesAsk, PlacesList};
use tisty_plugin::calls::{Fault, Refused, json, read};

use super::Asked;
use super::mirror::here::names;
use crate::plugin_files;
use crate::plugins::asking;
use crate::plugins::kept::placed;
use crate::{Session, held};

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    match asked.door.name {
        // What the person is shown: the window asks them with it, and the plugin is told only what they chose.
        "places.ask" => {
            let args = read::<PlacesAsk>(asked.args)?;
            let session = asked.app.state::<Mutex<Session>>();
            let state = Arc::clone(&held(&session).state);
            let mirrored = |place: &str| names(&state, asked.record, place);
            Ok(json(&asking::placed::ask(
                asked.app,
                asked.label,
                asked.record,
                args,
                &mirrored,
            )?)?)
        }
        "places.list" => {
            read::<PlacesList>(asked.args)?;
            Ok(json(&placed::list(asked.app, asked.label, asked.record)?)?)
        }
        "files.list" => plugin_files::list(asked),
        "files.read" => plugin_files::read(asked),
        "files.add" => plugin_files::add(asked),
        _ => Err(Refused::Unknown.into()),
    }
}
