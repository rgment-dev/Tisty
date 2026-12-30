use serde_json::Value;
use tisty_plugin::calls::files::{PlacesAsk, PlacesList};
use tisty_plugin::calls::{Fault, Refused, read};

use super::Asked;
use crate::plugin_bridge::json;
use crate::plugin_placed;

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    match asked.door.name {
        // What the person is shown: the window asks them with it, and the plugin is told only what they chose.
        "places.ask" => {
            let args = read::<PlacesAsk>(asked.args)?;
            Ok(json(&plugin_placed::ask(
                asked.app,
                asked.label,
                asked.record,
                args,
            )?)?)
        }
        "places.list" => {
            read::<PlacesList>(asked.args)?;
            Ok(json(&plugin_placed::list(
                asked.app,
                asked.label,
                asked.record,
            )?)?)
        }
        _ => Err(Refused::Unknown.into()),
    }
}
