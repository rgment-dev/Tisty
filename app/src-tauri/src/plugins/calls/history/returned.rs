//! What only the window asks: whether the versions may be shown, and the yes to going back to one.

use std::sync::Mutex;

use serde_json::Value;
use tisty_plugin::calls::things::Settled;
use tisty_plugin::calls::{Refused, read};
use tisty_plugin::placed::Places;

use super::RESTORE;
use super::answer::Past;
use crate::Session;
use crate::plugins::Pass;
use crate::plugins::kept::found::{caught_up, doc_named};
use crate::viewing::Stirred;

/// Whether it may ask to go back on that document, so Tisty may show its versions to the person.
pub fn returns(now: &Session, pass: &Pass, doc: &str) -> bool {
    let kept = doc_named(&now.state, doc);
    kept.is_some_and(|kept| pass.reaches_doc(&now.state, kept, RESTORE))
}

/// Goes back to the version the person said yes to: it is judged again, and a document that moved refuses.
pub fn gone_back(
    session: &Mutex<Session>,
    pass: &Pass,
    (args, over): (&Value, &str),
    stopped: &dyn Fn() -> bool,
) -> Result<(Settled, Option<Stirred>), Refused> {
    let past = Past {
        session,
        pass,
        stopped,
        for_once: &Places::default,
    };
    caught_up(session)
        .and_then(|()| past.restored(&read(args)?, over))
        .map_err(|fault| fault.why)
}
