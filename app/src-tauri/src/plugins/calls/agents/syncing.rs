use serde_json::Value;
use tisty_core::api::syncing::agents::Ledger;
use tisty_plugin::calls::agents::{AgentsRunSync, AgentsSetSync};
use tisty_plugin::calls::{Fault, Text, read};
use tisty_plugin::record::Installed;

use super::answer::{files_told, said_yes};
use crate::Session;
use crate::plugin_bridge::Refused;
use crate::plugins::asking::agents::write::kept_up;
use crate::wiring::agents::Homes;

// The switch of the whole folder, asked for as the assistant with no name.
const WHOLE: &str = "";

// Here the first yes may still be missing: the window asks for it, in the dialog that is Tisty's own.
pub fn checked(
    session: &Session,
    record: &Installed,
    here: &str,
    args: &Value,
) -> Result<Value, Fault> {
    let AgentsRunSync {} = read(args)?;
    files_told(session, record)?;
    kept_up(session)?;
    let ledger = Ledger::open(session.paths.data(), here);
    match said_yes(session, &ledger) && !ledger.syncs(WHOLE) {
        true => Err(Refused::AgentsOff.into()),
        false => Ok(Value::Null),
    }
}

pub fn turning(
    session: &Session,
    record: &Installed,
    homes: &Homes,
    here: &str,
    args: &Value,
) -> Result<Value, Fault> {
    let AgentsSetSync { on, agent } = read(args)?;
    files_told(session, record)?;
    let ledger = Ledger::open(session.paths.data(), here);
    let one = agent.0.as_ref().map(Text::as_str);
    if one.is_some_and(|id| !homes.detected().iter().any(|found| found.id == id)) {
        return Err(Refused::Missing.into());
    }
    if on {
        kept_up(session)?;
        // Turned on alone it would still sync nothing.
        if one.is_some() && said_yes(session, &ledger) && !ledger.syncs(WHOLE) {
            return Err(Refused::AgentsOff.into());
        }
    }
    Ok(Value::Null)
}

#[cfg(test)]
#[path = "syncing_test.rs"]
mod tests;
