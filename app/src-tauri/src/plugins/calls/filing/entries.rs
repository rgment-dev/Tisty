use std::sync::Mutex;

use serde_json::Value;
use tisty_plugin::calls::Fault;
use tisty_plugin::calls::things::{Outcome, Settled};

use super::answer::docs_told;
use crate::Session;
use crate::plugins::asking::called::Called;
use crate::plugins::asking::writing::{handed, placed};
use crate::plugins::kept::undo::{Did, Done, offer};
use crate::to_window::wrote_in;

pub fn answer(asked: &Called<'_>) -> Result<Value, Fault> {
    use tauri::Manager;
    let session = asked.app.state::<Mutex<Session>>();
    let hand = handed(asked.app, asked.pass, asked.hand);
    let (written, taken) = placed::removed(&session, asked.pass, asked.args, &hand, asked.stopped)?;
    for stirred in written.stirred {
        wrote_in(asked.app, stirred);
    }
    let said = Settled {
        answer: Outcome::Done,
        things: docs_told(std::iter::once(taken.file.clone()))?,
        print: written.said["print"].as_str().map(str::to_owned),
        review: None,
    };
    let done = Done::new(Did::EntriesGone, &taken.title).several(taken.count());
    let taken = Mutex::new(taken);
    offer(asked.app, asked.pass.id(), vec![done], move |app| {
        let session = app.state::<Mutex<Session>>();
        let back = placed::returned(&session, &taken);
        if let Some(stirred) = back.stirred {
            wrote_in(app, stirred);
        }
        back.ended
    });
    Ok(tisty_plugin::calls::json(&said)?)
}
