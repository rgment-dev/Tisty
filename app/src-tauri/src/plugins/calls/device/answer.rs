use serde_json::Value;
use tauri::Manager;
use tisty_plugin::calls::{Fault, Refused, json as said};

use super::{programs, recording};
use crate::plugin_next::Asked;

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    match asked.door.name {
        "device.findPrograms" => {
            let looking = asked.app.state::<programs::Looking>();
            let all = programs::found(asked.record, asked.args, &looking, asked.stopped)?;
            Ok(said(&all)?)
        }
        "device.record" => recording::record(asked),
        _ => Err(Refused::Unknown.into()),
    }
}
