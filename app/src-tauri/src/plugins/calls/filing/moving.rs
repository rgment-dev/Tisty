use std::sync::Mutex;

use serde_json::Value;
use tisty_plugin::calls::filing::DocsMove;
use tisty_plugin::calls::things::{Outcome, Settled};
use tisty_plugin::calls::{Fault, Refused, read};

use super::answer::docs_told;
use crate::plugins::Pass;
use crate::plugins::asking::called::Called;
use crate::plugins::asking::writing::moving::{Route, routed};
use crate::plugins::asking::writing::stood::{self, Moved};
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::undo::{Did, Done, offer};
use crate::to_window::wrote_beyond;
use crate::{Answer, Session, held};

pub fn answer(asked: &Called<'_>) -> Result<Value, Fault> {
    use tauri::Manager;
    let session = asked.app.state::<Mutex<Session>>();
    let went: DocsMove = read(asked.args)?;
    let archived = went.archived.0 == Some(true);
    let (files, titles, moved) = moved(&session, asked.pass, went, asked.stopped)?;
    if !moved.is_empty() {
        wrote_beyond(asked.app);
        let did = match archived {
            true => Did::DocArchived,
            false => Did::DocMoved,
        };
        let done = titles.iter().map(|title| Done::new(did, title)).collect();
        offer(asked.app, asked.pass.id(), done, move |app| {
            undone(&app.state::<Mutex<Session>>(), &moved)?;
            wrote_beyond(app);
            Ok(())
        });
    }
    let said = Settled {
        answer: Outcome::Done,
        things: docs_told(files.into_iter())?,
        print: None,
        review: None,
    };
    Ok(tisty_plugin::calls::json(&said)?)
}

type Went = (Vec<String>, Vec<String>, Moved);

fn moved(
    session: &Mutex<Session>,
    pass: &Pass,
    asked: DocsMove,
    stopped: &dyn Fn() -> bool,
) -> Result<Went, Fault> {
    caught_up(session)?;
    let mut now = held(session);
    let Route {
        files, titles, ops, ..
    } = routed(&now, pass, asked, false)?;
    if stopped() {
        return Err(Refused::Cancelled.into());
    }
    let moved = stood::moved(&mut now, pass.id(), ops)?;
    Ok((files, titles, moved))
}

/// Every one goes back, or none when any of them was moved since.
fn undone(session: &Mutex<Session>, moved: &Moved) -> Answer<()> {
    let mut now = held(session);
    now.reload()?;
    let ops = moved.back(&now.state)?;
    now.commit_all(ops)?;
    Ok(())
}

#[cfg(test)]
#[path = "moving_test.rs"]
mod tests;
