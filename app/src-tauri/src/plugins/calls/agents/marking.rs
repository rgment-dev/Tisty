use std::sync::Mutex;

use serde_json::Value;
use tisty_core::api::mcp::hook_meter::Period;
use tisty_plugin::calls::agents::AgentsSetMeterMark;
use tisty_plugin::calls::agents::meters::MeterPeriod;
use tisty_plugin::calls::{Answer, Answered, Fault, json as said, read};
use tisty_plugin::record::Installed;

use crate::answers::user_hooks;
use crate::plugin_bridge::Refused;
use crate::plugins::asking::agents::hooks::reached;
use crate::{Session, held};

pub fn period(asked: Option<MeterPeriod>) -> Period {
    match asked.unwrap_or_default() {
        MeterPeriod::Change => Period::Change,
        MeterPeriod::Week => Period::Week,
        MeterPeriod::Month => Period::Month,
    }
}

// It writes in no document and in no file of an assistant, so a locked one can be counted from now on too.
pub fn call(session: &Mutex<Session>, record: &Installed, args: &Value) -> Result<Value, Fault> {
    let AgentsSetMeterMark { id, on } = read(args)?;
    let mut session = held(session);
    session.reload().map_err(|_| Refused::Failed)?;
    if !reached(&session, record, id.as_str()) {
        return Err(Refused::Missing.into());
    }
    user_hooks::meter_marked(&*session, id.as_str(), on)
        .ok_or(Refused::Missing)?
        .map_err(|_| Refused::Failed)?;
    Ok(said(&Answered {
        answer: Answer::Done,
    })?)
}

#[cfg(test)]
#[path = "marking_test.rs"]
mod tests;
