use std::sync::Mutex;

use serde_json::Value;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::Fault;
use tisty_plugin::record::Installed;

use super::{Hand, Written};
use crate::Session;
use crate::plugins::asking::changed::Looked;
use crate::plugins::door::pass::let_in;

/// What that plugin is answered, let in as the door would.
pub(crate) fn call(
    session: &Mutex<Session>,
    record: &Installed,
    method: Method,
    args: &Value,
    hand: &Hand,
    stopped: &dyn Fn() -> bool,
) -> Result<Written, Fault> {
    let pass = let_in(record.clone(), method)?;
    super::call(session, &pass, method, args, hand, stopped)
}

pub(crate) fn leaving(
    session: &Mutex<Session>,
    record: &Installed,
    args: &Value,
    hand: &Hand,
    stopped: &dyn Fn() -> bool,
) -> Result<Looked, Fault> {
    let pass = let_in(record.clone(), Method::DocsDeleteEntry)?;
    super::leaving(session, &pass, args, hand, stopped)
}
