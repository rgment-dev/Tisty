use serde_json::Value;
use tauri::Manager;
use tisty_plugin::calls::{Fault, Refused, json as said};

use super::{programs, recording};
use crate::plugins::asking::called::Called;

pub fn answer(called: &Called<'_>) -> Result<Value, Fault> {
    match called.door.name {
        "device.findPrograms" => {
            let looking = called.app.state::<programs::Looking>();
            let all = programs::found(called.pass, called.args, &looking, called.stopped)?;
            Ok(said(&all)?)
        }
        "device.record" => recording::record(called),
        _ => Err(Refused::Unknown.into()),
    }
}
